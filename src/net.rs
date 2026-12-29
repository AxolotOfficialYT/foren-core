//! Tiny HTTP/1.1 client built on `std::net` and `rustls`. Supports `http://` and `https://`.

use std::fmt;
use std::io::{Cursor, ErrorKind, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use brotli::Decompressor as BrotliDecoder;
use encoding_rs::Encoding;
use flate2::read::{DeflateDecoder, MultiGzDecoder, ZlibDecoder};
use rustls::pki_types::ServerName;

use crate::url::Url;

pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);
pub const MAX_REDIRECTS: usize = 5;
pub const MAX_RESPONSE_SIZE: usize = 16 * 1024 * 1024;
/// Upper bound on the size of a response body after Content-Encoding decoding.
pub const MAX_DECOMPRESSED_SIZE: usize = 32 * 1024 * 1024;
/// Upper bound on the size of a request body accepted by [`fetch_request`].
pub const MAX_REQUEST_BODY: usize = 16 * 1024 * 1024;
const ACCEPT_ENCODING: &str = "gzip, deflate, br";
const DEFAULT_ACCEPT: &str = "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8";
const USER_AGENT: &str = "Foren/0.46";

#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status: u16,
    pub reason: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub final_url: Url,
}

impl HttpResponse {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// Lossy UTF-8 view of the body (kept for backwards compatibility).
    /// Prefer [`decode_body`] / [`HttpResponse::decoded_body`] when charset
    /// information may be present.
    pub fn body_text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    /// Decode the body using the response `Content-Type` charset, HTML meta
    /// charset sniffing, BOMs and UTF-8 fallback.
    pub fn decoded_body(&self) -> (String, &'static str) {
        decode_body(&self.body, self.header("content-type"))
    }
}

/// Decode a response body into text.
///
/// Precedence: BOM > `Content-Type` charset parameter > HTML `<meta>` charset
/// (for HTML documents, scanned in the first 2048 bytes) > UTF-8.
/// Returns the decoded text and the canonical encoding label actually used.
pub fn decode_body(bytes: &[u8], content_type: Option<&str>) -> (String, &'static str) {
    let encoding = detect_encoding(bytes, content_type);
    let (decoded, _, _) = encoding.decode(bytes);
    (decoded.into_owned(), encoding.name())
}

fn detect_encoding(bytes: &[u8], content_type: Option<&str>) -> &'static Encoding {
    // A BOM is the strongest signal.
    if let Some((encoding, _)) = Encoding::for_bom(bytes) {
        return encoding;
    }

    // Transport-level charset parameter.
    if let Some(ct) = content_type {
        if let Some(label) = charset_param(ct) {
            if let Some(encoding) = Encoding::for_label(label.as_bytes()) {
                return encoding;
            }
        }
    }

    // HTML meta prescan, only for HTML-ish/missing content types.
    let html_like = match content_type {
        None => true,
        Some(ct) => {
            let mime = ct.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
            mime.is_empty()
                || mime.contains("html")
                || mime.contains("xml")
                || mime == "application/octet-stream"
        }
    };
    if html_like {
        if let Some(label) = sniff_meta_charset(bytes) {
            if let Some(encoding) = Encoding::for_label(label.as_bytes()) {
                return encoding;
            }
        }
    }

    encoding_rs::UTF_8
}

/// Extract a `charset=...` parameter from a Content-Type header value or a
/// `<meta>` `content` attribute.
fn charset_param(value: &str) -> Option<&str> {
    for part in value.split(';') {
        let Some((name, val)) = part.split_once('=') else {
            continue;
        };
        if !name.trim().eq_ignore_ascii_case("charset") {
            continue;
        }
        let val = val
            .trim()
            .trim_matches(|c| c == '"' || c == '\'')
            .trim();
        if !val.is_empty() {
            return Some(val);
        }
    }
    None
}

fn sniff_meta_charset(bytes: &[u8]) -> Option<String> {
    let head_len = bytes.len().min(2048);
    let head = String::from_utf8_lossy(&bytes[..head_len]).to_ascii_lowercase();
    let mut rest = head.as_str();
    while let Some(pos) = rest.find("<meta") {
        let after = &rest[pos + 5..];
        if !after
            .chars()
            .next()
            .map(|c| c.is_ascii_whitespace() || c == '/')
            .unwrap_or(false)
        {
            rest = after;
            continue;
        }
        let end = after.find('>').unwrap_or(after.len());
        let tag = &after[..end];
        let attrs = parse_tag_attrs(tag);
        for (name, value) in &attrs {
            if *name == "charset" {
                let label = value.trim();
                if !label.is_empty() {
                    return Some(label.to_string());
                }
            }
        }
        let is_http_equiv = attrs
            .iter()
            .find(|(name, _)| *name == "http-equiv")
            .map(|(_, value)| value.trim() == "content-type")
            .unwrap_or(false);
        if is_http_equiv {
            if let Some((_, content)) = attrs.iter().find(|(name, _)| *name == "content") {
                if let Some(label) = charset_param(content) {
                    return Some(label.to_string());
                }
            }
        }
        rest = if end < after.len() {
            &after[end + 1..]
        } else {
            ""
        };
    }
    None
}

fn parse_tag_attrs(tag: &str) -> Vec<(&str, &str)> {
    let mut out = Vec::new();
    let bytes = tag.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    while i < len {
        while i < len && (bytes[i].is_ascii_whitespace() || bytes[i] == b'/') {
            i += 1;
        }
        let name_start = i;
        while i < len && !bytes[i].is_ascii_whitespace() && bytes[i] != b'=' && bytes[i] != b'/' {
            i += 1;
        }
        if i == name_start {
            i += 1;
            continue;
        }
        let name = &tag[name_start..i];
        while i < len && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i < len && bytes[i] == b'=' {
            i += 1;
            while i < len && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            let value;
            if i < len && (bytes[i] == b'"' || bytes[i] == b'\'') {
                let quote = bytes[i];
                i += 1;
                let value_start = i;
                while i < len && bytes[i] != quote {
                    i += 1;
                }
                value = &tag[value_start..i];
                if i < len {
                    i += 1;
                }
            } else {
                let value_start = i;
                while i < len && !bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                value = &tag[value_start..i];
            }
            out.push((name, value));
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetError {
    UnsupportedScheme(String),
    InvalidUrl(String),
    Dns(String),
    Connect(String),
    Io(String),
    BadResponse(String),
    TooManyRedirects,
    Cancelled,
}

impl fmt::Display for NetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NetError::UnsupportedScheme(s) => {
                write!(f, "unsupported URL scheme '{s}' (only http and https are supported)")
            }
            NetError::InvalidUrl(m) => write!(f, "invalid URL: {m}"),
            NetError::Dns(m) => write!(f, "could not resolve host: {m}"),
            NetError::Connect(m) => write!(f, "connection failed: {m}"),
            NetError::Io(m) => write!(f, "network error: {m}"),
            NetError::BadResponse(m) => write!(f, "malformed HTTP response: {m}"),
            NetError::TooManyRedirects => write!(f, "too many redirects"),
            NetError::Cancelled => write!(f, "request cancelled"),
        }
    }
}

impl std::error::Error for NetError {}

fn is_cancelled(alive: Option<&AtomicBool>) -> bool {
    alive.map(|a| !a.load(Ordering::Relaxed)).unwrap_or(false)
}

fn check_cancelled(alive: Option<&AtomicBool>) -> Result<(), NetError> {
    if is_cancelled(alive) {
        Err(NetError::Cancelled)
    } else {
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Cookie jar
// ---------------------------------------------------------------------------

const MAX_COOKIES: usize = 500;

#[derive(Debug, Clone)]
struct StoredCookie {
    name: String,
    value: String,
    /// Canonical lowercase domain, without a leading dot.
    domain: String,
    host_only: bool,
    path: String,
    secure: bool,
    http_only: bool,
    /// Stored SameSite policy (`Strict`, `Lax`, `None`) if supplied.
    /// Enforced when a request carries an explicit [`CookiePolicy::SameSite`]
    /// context; otherwise cookies are sent unrestricted for back-compat.
    same_site: Option<String>,
    /// Expiry as Unix timestamp in seconds; `None` means session cookie.
    expires_at: Option<u64>,
    /// Insertion sequence used for deterministic ordering and oldest-first eviction.
    created_seq: u64,
}

impl StoredCookie {
    fn is_expired(&self, now_unix: u64) -> bool {
        matches!(self.expires_at, Some(exp) if exp <= now_unix)
    }

    fn domain_matches(&self, host: &str) -> bool {
        if self.host_only {
            return host == self.domain;
        }
        if host == self.domain {
            return true;
        }
        host.len() > self.domain.len()
            && host.ends_with(self.domain.as_str())
            && host.as_bytes()[host.len() - self.domain.len() - 1] == b'.'
    }

    fn path_matches(&self, request_path: &str) -> bool {
        let cookie_path = self.path.as_str();
        if request_path == cookie_path {
            return true;
        }
        if let Some(rest) = request_path.strip_prefix(cookie_path) {
            return cookie_path.ends_with('/') || rest.starts_with('/');
        }
        false
    }

    fn matches_request(&self, host: &str, request_path: &str, is_https: bool, now_unix: u64) -> bool {
        !self.is_expired(now_unix)
            && (!self.secure || is_https)
            && self.domain_matches(host)
            && self.path_matches(request_path)
    }

    /// Return whether this cookie's explicit SameSite attribute permits it in
    /// a request context. `same_site` means the request target and initiator
    /// share a [`site_key`]. Unspecified SameSite always passes (back-compat).
    fn same_site_allows(&self, same_site: bool, top_level: bool, safe_method: bool) -> bool {
        match self.same_site.as_deref() {
            Some(v) if v.eq_ignore_ascii_case("strict") => same_site,
            Some(v) if v.eq_ignore_ascii_case("lax") => {
                same_site || (top_level && safe_method)
            }
            // SameSite=None and unspecified attributes are always sent.
            _ => true,
        }
    }
}

/// How [`fetch_request`] selects cookies for each hop of a request.
///
/// Defaults to [`CookiePolicy::Unrestricted`] so existing callers behave
/// exactly as before.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum CookiePolicy {
    /// Send every matching cookie, ignoring explicit SameSite attributes.
    #[default]
    Unrestricted,
    /// Never attach a `Cookie` header (also drops a caller-supplied one).
    Omit,
    /// Apply SameSite filtering relative to the initiating document context.
    SameSite {
        /// Initiator site key, as returned by [`site_key`].
        site_key: String,
        /// Whether the request is a top-level navigation.
        top_level: bool,
        /// Whether the request uses a safe method (`GET`, `HEAD`, `OPTIONS`,
        /// `TRACE`).
        safe_method: bool,
    },
    /// Attach cookies only to hops whose canonical origin
    /// (`scheme://host:port`) matches `origin`. Used by fetch's default
    /// `credentials: "same-origin"` mode so a request redirected cross-origin
    /// does not leak cookies. Matching hops are same-site with the initiator,
    /// so every explicit SameSite attribute is allowed.
    SameOrigin { origin: String },
}

/// Approximate site key (`scheme://eTLD+1`) used for SameSite comparisons.
///
/// This is intentionally a simple eTLD+1 approximation rather than a full
/// Public Suffix List implementation: for multi-label DNS hosts we keep only
/// the last two labels (`a.b.example.co.uk` -> `co.uk`), which may over-share
/// sites under multi-label public suffixes such as `co.uk`. IP literals,
/// `localhost`, and single/two-label hosts keep the whole host. The scheme is
/// included so http and https are treated as distinct sites.
pub fn site_key(url: &Url) -> String {
    let scheme = url.scheme.to_ascii_lowercase();
    let host = url.host.to_ascii_lowercase();
    let host_key = if is_ip_host(&host) || host == "localhost" {
        host.clone()
    } else {
        let labels: Vec<&str> = host.split('.').filter(|label| !label.is_empty()).collect();
        if labels.len() > 2 {
            format!("{}.{}", labels[labels.len() - 2], labels[labels.len() - 1])
        } else {
            host.clone()
        }
    };
    format!("{scheme}://{host_key}")
}

/// Canonical origin (`scheme://host:port`) matching
/// `storage::origin_of_url` in the browser crate.
fn canonical_origin(url: &Url) -> Option<String> {
    if !url.has_authority || url.host.is_empty() {
        return None;
    }
    let scheme = url.scheme.to_ascii_lowercase();
    if scheme.is_empty()
        || matches!(
            scheme.as_str(),
            "about" | "blob" | "data" | "file" | "javascript" | "mailto"
        )
    {
        return None;
    }
    let host = url.host.to_ascii_lowercase();
    match url.effective_port() {
        Some(port) => Some(format!("{scheme}://{host}:{port}")),
        None => Some(format!("{scheme}://{host}")),
    }
}

#[derive(Default)]
struct JarState {
    cookies: Vec<StoredCookie>,
    next_seq: u64,
}

fn cookie_jar() -> &'static Mutex<JarState> {
    static JAR: OnceLock<Mutex<JarState>> = OnceLock::new();
    JAR.get_or_init(|| Mutex::new(JarState::default()))
}

fn lock_jar() -> MutexGuard<'static, JarState> {
    cookie_jar()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn prune_expired(jar: &mut JarState, now: u64) {
    jar.cookies.retain(|c| !c.is_expired(now));
}

fn upsert_cookie(jar: &mut JarState, mut cookie: StoredCookie) {
    // RFC 6265 5.3 step 11: replacing a cookie keeps its original creation
    // time, so overwrites do not disturb longest-path / oldest-first ordering.
    if let Some(existing) = jar.cookies.iter().find(|c| {
        c.name == cookie.name && c.domain == cookie.domain && c.path == cookie.path
    }) {
        cookie.created_seq = existing.created_seq;
    }
    jar.cookies.retain(|c| {
        !(c.name == cookie.name && c.domain == cookie.domain && c.path == cookie.path)
    });
    while jar.cookies.len() >= MAX_COOKIES {
        let Some((oldest_idx, _)) = jar
            .cookies
            .iter()
            .enumerate()
            .min_by_key(|(_, c)| c.created_seq)
        else {
            break;
        };
        jar.cookies.remove(oldest_idx);
    }
    jar.cookies.push(cookie);
}

fn remove_cookie_identity(jar: &mut JarState, name: &str, domain: &str, path: &str) {
    jar.cookies
        .retain(|c| !(c.name == name && c.domain == domain && c.path == path));
}

fn cookie_header_with(url: &Url, include: impl Fn(&StoredCookie) -> bool) -> Option<String> {
    let scheme = url.scheme.as_str();
    if !matches!(scheme, "http" | "https") {
        return None;
    }
    let is_https = scheme == "https";
    let host = url.host.to_ascii_lowercase();
    let request_path = if url.path.is_empty() {
        "/"
    } else {
        url.path.as_str()
    };
    let now = now_unix();
    let jar = lock_jar();
    let mut matching: Vec<&StoredCookie> = jar
        .cookies
        .iter()
        .filter(|c| c.matches_request(&host, request_path, is_https, now) && include(c))
        .collect();
    if matching.is_empty() {
        return None;
    }
    matching.sort_by(|a, b| {
        b.path
            .len()
            .cmp(&a.path.len())
            .then_with(|| a.created_seq.cmp(&b.created_seq))
    });
    let mut header = String::new();
    for (idx, cookie) in matching.iter().enumerate() {
        if idx > 0 {
            header.push_str("; ");
        }
        header.push_str(&cookie.name);
        header.push('=');
        header.push_str(&cookie.value);
    }
    Some(header)
}

/// Return the `Cookie` header value for `url` from the global jar, or `None`
/// when no unexpired cookies match. This does not mutate the jar.
pub fn cookie_header_for(url: &Url) -> Option<String> {
    cookie_header_with(url, |_| true)
}

/// Internal policy-aware variant of [`cookie_header_for`].
fn cookie_header_for_policy(url: &Url, policy: &CookiePolicy) -> Option<String> {
    match policy {
        CookiePolicy::Unrestricted => cookie_header_for(url),
        CookiePolicy::Omit => None,
        CookiePolicy::SameSite {
            site_key: initiator_site,
            top_level,
            safe_method,
        } => {
            let same_site = site_key(url) == *initiator_site;
            cookie_header_with(url, |cookie| {
                cookie.same_site_allows(same_site, *top_level, *safe_method)
            })
        }
        CookiePolicy::SameOrigin { origin } => {
            if canonical_origin(url).as_deref() != Some(origin.as_str()) {
                return None;
            }
            cookie_header_for(url)
        }
    }
}

/// Remove all cookies from the global jar.
pub fn clear_cookies() {
    let mut jar = lock_jar();
    jar.cookies.clear();
    jar.next_seq = 0;
}

/// Number of unexpired cookies currently stored in the global jar.
pub fn cookie_count() -> usize {
    let now = now_unix();
    lock_jar()
        .cookies
        .iter()
        .filter(|c| !c.is_expired(now))
        .count()
}

/// Serialize all unexpired persistent cookies as Set-Cookie-like lines:
///
/// `name=value; Domain=<domain>; [HostOnly; ]Path=<path>[; Secure][; HttpOnly][; SameSite=<policy>][; Expires=<unix-seconds>]`
///
/// `Expires` is an absolute Unix timestamp in seconds. Session cookies (no
/// `Expires`/`Max-Age`) are intentionally omitted so they stay in memory only
/// and do not survive a browser restart. `HostOnly` is a non-standard marker
/// used by [`import_cookies`] so host-only cookies are not broadened to
/// subdomains.
pub fn export_cookies() -> Vec<String> {
    let now = now_unix();
    let mut jar = lock_jar();
    prune_expired(&mut jar, now);
    let mut out = Vec::with_capacity(jar.cookies.len());
    for cookie in &jar.cookies {
        // Standard cookie persistence: session cookies are memory-only.
        if cookie.expires_at.is_none() {
            continue;
        }
        let mut line = format!("{}={}; Domain={}", cookie.name, cookie.value, cookie.domain);
        if cookie.host_only {
            line.push_str("; HostOnly");
        }
        line.push_str("; Path=");
        line.push_str(&cookie.path);
        if cookie.secure {
            line.push_str("; Secure");
        }
        if cookie.http_only {
            line.push_str("; HttpOnly");
        }
        if let Some(same_site) = &cookie.same_site {
            line.push_str("; SameSite=");
            line.push_str(same_site);
        }
        if let Some(exp) = cookie.expires_at {
            line.push_str(&format!("; Expires={exp}"));
        }
        out.push(line);
    }
    out
}

/// Best-effort import of lines produced by [`export_cookies`] (or similar
/// Set-Cookie-like lines). `Domain` is required; malformed/expired lines are
/// skipped. Existing cookies with the same name/domain/path are replaced.
pub fn import_cookies(lines: &[String]) {
    let now = now_unix();
    let now_i = now as i64;
    let mut jar = lock_jar();
    prune_expired(&mut jar, now);
    for line in lines {
        let mut parts = line.split(';');
        let Some(first) = parts.next() else {
            continue;
        };
        let Some((name_raw, value_raw)) = first.split_once('=') else {
            continue;
        };
        let name = name_raw.trim();
        let value = value_raw.trim();
        if !is_valid_cookie_name(name) || !is_valid_cookie_value(value) {
            continue;
        }
        let mut domain: Option<String> = None;
        let mut path = "/".to_string();
        let mut secure = false;
        let mut http_only = false;
        let mut same_site: Option<String> = None;
        let mut host_only = false;
        let mut expires_at: Option<u64> = None;
        let mut max_age: Option<i64> = None;
        for raw_attr in parts {
            let raw_attr = raw_attr.trim();
            if raw_attr.is_empty() {
                continue;
            }
            let (key, val) = match raw_attr.split_once('=') {
                Some((k, v)) => (k.trim(), Some(v.trim())),
                None => (raw_attr, None),
            };
            match key.to_ascii_lowercase().as_str() {
                "domain" => {
                    if let Some(v) = val {
                        let d = v.trim().trim_start_matches('.').to_ascii_lowercase();
                        if !d.is_empty()
                            && !d.chars().any(|c| c.is_control() || c.is_whitespace())
                        {
                            domain = Some(d);
                        }
                    }
                }
                "path" => {
                    if let Some(v) = val {
                        if v.starts_with('/') && !v.chars().any(|c| c.is_control()) {
                            path = v.to_string();
                        }
                    }
                }
                "secure" => secure = true,
                "httponly" | "http-only" => http_only = true,
                "samesite" => {
                    if let Some(v) = val {
                        if let Some(canonical) = canonical_same_site(v) {
                            same_site = Some(canonical);
                        }
                    }
                }
                "hostonly" | "host-only" => host_only = true,
                "expires" => {
                    if let Some(v) = val {
                        if let Ok(ts) = v.trim().parse::<i64>() {
                            expires_at = Some(if ts > 0 { ts as u64 } else { 0 });
                        } else if let Some(ts) = parse_http_date(v) {
                            expires_at = Some(if ts > 0 { ts as u64 } else { 0 });
                        }
                    }
                }
                "max-age" => {
                    if let Some(v) = val {
                        if let Ok(secs) = v.trim().parse::<i64>() {
                            max_age = Some(secs);
                        }
                    }
                }
                _ => {}
            }
        }
        let Some(domain) = domain else {
            continue;
        };
        if let Some(secs) = max_age {
            if secs <= 0 {
                remove_cookie_identity(&mut jar, name, &domain, &path);
                continue;
            }
            expires_at = Some(now.saturating_add(secs as u64));
        }
        if let Some(exp) = expires_at {
            if exp <= now || (exp as i64) <= now_i {
                remove_cookie_identity(&mut jar, name, &domain, &path);
                continue;
            }
        }
        let seq = jar.next_seq;
        jar.next_seq += 1;
        upsert_cookie(
            &mut jar,
            StoredCookie {
                name: name.to_string(),
                value: value.to_string(),
                domain,
                host_only,
                path,
                secure,
                http_only,
                same_site,
                expires_at,
                created_seq: seq,
            },
        );
    }
}

fn is_valid_cookie_name(name: &str) -> bool {
    !name.is_empty()
        && !name.chars().any(|c| {
            c.is_control()
                || c.is_whitespace()
                || matches!(c, ';' | ',' | '=' | '"' | '\\')
        })
}

fn is_valid_cookie_value(value: &str) -> bool {
    !value.chars().any(|c| c.is_control() || c == ';')
}

fn domain_matches_host(host: &str, domain: &str) -> bool {
    if host == domain {
        return true;
    }
    host.len() > domain.len()
        && host.ends_with(domain)
        && host.as_bytes()[host.len() - domain.len() - 1] == b'.'
}

/// RFC 6265 default-path: directory portion of the request path.
fn default_cookie_path(request_path: &str) -> String {
    if request_path.is_empty() || !request_path.starts_with('/') {
        return "/".to_string();
    }
    if request_path.matches('/').count() <= 1 {
        return "/".to_string();
    }
    match request_path.rfind('/') {
        Some(0) | None => "/".to_string(),
        Some(idx) => request_path[..idx].to_string(),
    }
}

struct ParsedSetCookie {
    name: String,
    value: String,
    domain: String,
    host_only: bool,
    path: String,
    secure: bool,
    http_only: bool,
    same_site: Option<String>,
    delete: bool,
    expires_at: Option<u64>,
}

/// Normalize a `SameSite` attribute value to `Strict`, `Lax` or `None`.
fn canonical_same_site(value: &str) -> Option<String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "strict" => Some("Strict".to_string()),
        "lax" => Some("Lax".to_string()),
        "none" => Some("None".to_string()),
        _ => None,
    }
}

/// True if `host` (possibly bracketed IPv6) is an IP literal rather than a
/// DNS name. IP hosts can only ever receive host-only cookies.
fn is_ip_host(host: &str) -> bool {
    let bare = host
        .strip_prefix('[')
        .and_then(|h| h.strip_suffix(']'))
        .unwrap_or(host);
    bare.parse::<std::net::IpAddr>().is_ok()
}

fn parse_set_cookie(url: &Url, header: &str) -> Option<ParsedSetCookie> {
    let mut parts = header.split(';');
    let first = parts.next()?.trim();
    let (name_raw, value_raw) = first.split_once('=')?;
    let name = name_raw.trim();
    let value = value_raw.trim();
    if !is_valid_cookie_name(name) || !is_valid_cookie_value(value) {
        return None;
    }

    let host = url.host.to_ascii_lowercase();
    let mut domain_attr: Option<String> = None;
    let mut path_attr: Option<String> = None;
    let mut secure = false;
    let mut http_only = false;
    let mut same_site: Option<String> = None;
    let mut max_age: Option<i64> = None;
    let mut expires_unix: Option<i64> = None;

    for raw_attr in parts {
        let raw_attr = raw_attr.trim();
        if raw_attr.is_empty() {
            continue;
        }
        let (key, val) = match raw_attr.split_once('=') {
            Some((k, v)) => (k.trim(), Some(v.trim())),
            None => (raw_attr, None),
        };
        match key.to_ascii_lowercase().as_str() {
            "path" => {
                if let Some(v) = val {
                    if v.starts_with('/') && !v.chars().any(|c| c.is_control()) {
                        path_attr = Some(v.to_string());
                    }
                }
            }
            "domain" => {
                if let Some(v) = val {
                    let mut d = v.trim().trim_start_matches('.').to_ascii_lowercase();
                    if d.is_empty() || d.chars().any(|c| c.is_control() || c.is_whitespace()) {
                        return None;
                    }
                    // Normalize bracketed IPv6 in the Domain attribute so it
                    // can be compared with the URL host.
                    if d.starts_with('[') && d.ends_with(']') && is_ip_host(&d) {
                        d = d[1..d.len() - 1].to_string();
                    }
                    let host_bare = host
                        .strip_prefix('[')
                        .and_then(|h| h.strip_suffix(']'))
                        .unwrap_or(&host);
                    if is_ip_host(&host) {
                        // RFC 6265 5.3 step 6: an IP host only accepts an
                        // exact Domain match and the cookie stays host-only.
                        if d != host && d != host_bare {
                            return None;
                        }
                        domain_attr = Some(host.clone());
                    } else {
                        if !domain_matches_host(&host, &d) {
                            return None;
                        }
                        domain_attr = Some(d);
                    }
                }
            }
            "max-age" => {
                if let Some(v) = val {
                    if let Ok(secs) = v.trim().parse::<i64>() {
                        max_age = Some(secs);
                    }
                }
            }
            "expires" => {
                if let Some(v) = val {
                    if let Some(ts) = parse_http_date(v) {
                        expires_unix = Some(ts);
                    }
                }
            }
            "secure" => secure = true,
            "httponly" => http_only = true,
            "samesite" => {
                if let Some(v) = val {
                    if let Some(canonical) = canonical_same_site(v) {
                        same_site = Some(canonical);
                    }
                }
            }
            _ => {}
        }
    }

    let (domain, host_only) = match domain_attr {
        Some(d) if is_ip_host(&host) => (d, true),
        Some(d) => (d, false),
        None => (host, true),
    };
    let path = path_attr.unwrap_or_else(|| default_cookie_path(&url.path));

    let now = now_unix();
    let now_i = now as i64;
    let mut delete = false;
    let mut expires_at = None;
    if let Some(secs) = max_age {
        if secs <= 0 {
            delete = true;
        } else {
            expires_at = Some(now.saturating_add(secs as u64));
        }
    } else if let Some(ts) = expires_unix {
        if ts <= now_i {
            delete = true;
        } else {
            expires_at = Some(ts as u64);
        }
    }

    Some(ParsedSetCookie {
        name: name.to_string(),
        value: value.to_string(),
        domain,
        host_only,
        path,
        secure,
        http_only,
        same_site,
        delete,
        expires_at,
    })
}

fn store_set_cookie(url: &Url, header: &str) {
    let Some(parsed) = parse_set_cookie(url, header) else {
        return;
    };
    let now = now_unix();
    let mut jar = lock_jar();
    prune_expired(&mut jar, now);
    if parsed.delete || matches!(parsed.expires_at, Some(exp) if exp <= now) {
        remove_cookie_identity(&mut jar, &parsed.name, &parsed.domain, &parsed.path);
        return;
    }
    let seq = jar.next_seq;
    jar.next_seq += 1;
    upsert_cookie(
        &mut jar,
        StoredCookie {
            name: parsed.name,
            value: parsed.value,
            domain: parsed.domain,
            host_only: parsed.host_only,
            path: parsed.path,
            secure: parsed.secure,
            http_only: parsed.http_only,
            same_site: parsed.same_site,
            expires_at: parsed.expires_at,
            created_seq: seq,
        },
    );
}

fn is_date_delimiter(b: u8) -> bool {
    b == 0x09
        || (0x20..=0x2F).contains(&b)
        || (0x3B..=0x40).contains(&b)
        || (0x5B..=0x60).contains(&b)
        || (0x7B..=0x7E).contains(&b)
}

fn parse_month(tok: &str) -> Option<u32> {
    let lower = tok.to_ascii_lowercase();
    match lower.get(..3)? {
        "jan" => Some(1),
        "feb" => Some(2),
        "mar" => Some(3),
        "apr" => Some(4),
        "may" => Some(5),
        "jun" => Some(6),
        "jul" => Some(7),
        "aug" => Some(8),
        "sep" => Some(9),
        "oct" => Some(10),
        "nov" => Some(11),
        "dec" => Some(12),
        _ => None,
    }
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = if month > 2 { month - 3 } else { month + 9 };
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m as u32, d as u32)
}

fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

/// Parse RFC 1123 (`Wed, 21 Oct 2015 07:28:00 GMT`), RFC 850
/// (`Wednesday, 21-Oct-15 07:28:00 GMT`) and asctime
/// (`Wed Oct 21 07:28:00 2015`) cookie dates into Unix seconds, following the
/// tolerant RFC 6265 section 5.1.1 algorithm.
fn parse_http_date(input: &str) -> Option<i64> {
    let bytes = input.as_bytes();
    let mut tokens: Vec<&str> = Vec::new();
    let mut start = 0;
    for (i, &b) in bytes.iter().enumerate() {
        if is_date_delimiter(b) {
            if i > start {
                tokens.push(&input[start..i]);
            }
            start = i + 1;
        }
    }
    if start < input.len() {
        tokens.push(&input[start..]);
    }

    let mut hour = None;
    let mut minute = None;
    let mut second = None;
    let mut day: Option<u32> = None;
    let mut month: Option<u32> = None;
    let mut year: Option<i64> = None;

    for tok in tokens {
        if hour.is_none() && tok.contains(':') {
            let parts: Vec<&str> = tok.split(':').collect();
            if parts.len() == 3
                && parts
                    .iter()
                    .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
            {
                if let (Ok(h), Ok(m), Ok(s)) = (
                    parts[0].parse::<u32>(),
                    parts[1].parse::<u32>(),
                    parts[2].parse::<u32>(),
                ) {
                    if h <= 23 && m <= 59 && s <= 59 {
                        hour = Some(h);
                        minute = Some(m);
                        second = Some(s);
                    }
                }
            }
            continue;
        }
        if !tok.bytes().all(|b| b.is_ascii_digit()) {
            if month.is_none() {
                if let Some(m) = parse_month(tok) {
                    month = Some(m);
                }
            }
            continue;
        }
        if day.is_none() {
            if let Ok(v) = tok.parse::<u32>() {
                if (1..=31).contains(&v) {
                    day = Some(v);
                    continue;
                }
            }
        }
        if year.is_none() {
            if let Ok(v) = tok.parse::<i64>() {
                year = Some(v);
            }
        }
    }

    let (Some(hour), Some(minute), Some(second)) = (hour, minute, second) else {
        return None;
    };
    let (Some(day), Some(month), Some(mut year)) = (day, month, year) else {
        return None;
    };
    if (70..=99).contains(&year) {
        year += 1900;
    } else if (0..=69).contains(&year) {
        year += 2000;
    }
    if year < 1601 || year > 9999 {
        return None;
    }
    if day == 0 || day > days_in_month(year, month) {
        return None;
    }
    let days = days_from_civil(year, month as i64, day as i64);
    Some(days * 86400 + hour as i64 * 3600 + minute as i64 * 60 + second as i64)
}

/// Format a Unix timestamp (seconds) as an RFC 1123 / IMF-fixdate string,
/// e.g. `Wed, 21 Oct 2015 07:28:00 GMT`.
pub fn format_http_date(unix: u64) -> String {
    const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let days = (unix / 86400) as i64;
    let secs_of_day = unix % 86400;
    let (year, month, day) = civil_from_days(days);
    let weekday = ((days + 4).rem_euclid(7)) as usize;
    let hour = secs_of_day / 3600;
    let minute = (secs_of_day % 3600) / 60;
    let second = secs_of_day % 60;
    format!(
        "{}, {:02} {} {:04} {:02}:{:02}:{:02} GMT",
        WEEKDAYS[weekday],
        day,
        MONTHS[(month - 1) as usize],
        year,
        hour,
        minute,
        second
    )
}

// ---------------------------------------------------------------------------
// HTTP response cache (RFC 9111 basics)
// ---------------------------------------------------------------------------
//
// Deliberately conservative private cache policy:
// * Only GET/HEAD requests for http(s) URLs with an empty body are cached.
//   Requests with Authorization, Proxy-Authorization, Cookie, Range or
//   conditional headers bypass the cache; so do requests for which the cookie
//   jar would attach a Cookie header. Requests carrying URL credentials are
//   skipped too. Responses with Set-Cookie are never stored.
// * Only statuses 200, 203, 204, 300, 301, 404 and 410 are stored.
// * `Cache-Control: no-store` disables cache reads/writes. `no-cache` allows
//   storing but forces revalidation on every use. `max-age` wins over
//   `Expires`; `s-maxage` is ignored because this is a private cache. There is
//   no heuristic freshness: a response is stored only when it has explicit
//   freshness (Cache-Control/Expires) or a validator (ETag/Last-Modified), and
//   stale entries are revalidated with If-None-Match / If-Modified-Since.
// * 304 responses update stored headers and return the stored status/body.
//   Uncacheable network responses remove any previously stored variant.
// * Simple Vary fields (Accept, Accept-Encoding, Accept-Language, User-Agent,
//   Origin, Referer, Accept-Charset) are part of the variant key. Vary: *,
//   Vary: Cookie/Authorization and unknown Vary fields prevent storage.
// * Storage is bounded by entry count and total bytes, evicting least
//   recently used entries.

/// Maximum number of cached response variants kept in memory.
pub const MAX_CACHE_ENTRIES: usize = 256;
/// Maximum total bytes (bodies + headers + keys) kept in the response cache.
pub const MAX_CACHE_BYTES: usize = 32 * 1024 * 1024;

/// Cumulative counters for the in-memory HTTP response cache.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CacheStats {
    pub hits: u64,
    pub misses: u64,
    pub revalidations: u64,
    pub stores: u64,
    pub evictions: u64,
}

#[derive(Debug, Clone)]
struct CacheEntry {
    id: u64,
    url: String,
    method: String,
    status: u16,
    reason: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
    final_url: Url,
    vary: Vec<(String, String)>,
    stored_at: u64,
    initial_age: u64,
    freshness_lifetime: u64,
    no_cache: bool,
    size: usize,
    last_used: u64,
}

impl CacheEntry {
    fn current_age(&self, now: u64) -> u64 {
        self.initial_age
            .saturating_add(now.saturating_sub(self.stored_at))
    }

    fn is_fresh(&self, now: u64) -> bool {
        !self.no_cache
            && self.freshness_lifetime > 0
            && self.current_age(now) < self.freshness_lifetime
    }
}

#[derive(Debug, Default)]
struct CacheState {
    entries: Vec<CacheEntry>,
    bytes: usize,
    next_id: u64,
    clock: u64,
    stats: CacheStats,
}

fn cache_state() -> &'static Mutex<CacheState> {
    static CACHE: OnceLock<Mutex<CacheState>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(CacheState::default()))
}

fn lock_cache() -> MutexGuard<'static, CacheState> {
    cache_state()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Drop every cached response and reset cache statistics.
pub fn clear_cache() {
    let mut state = lock_cache();
    state.entries.clear();
    state.bytes = 0;
    state.stats = CacheStats::default();
}

/// Number of response variants currently held by the cache.
pub fn cache_entry_count() -> usize {
    lock_cache().entries.len()
}

/// Total bytes currently accounted to the response cache.
pub fn cache_byte_size() -> usize {
    lock_cache().bytes
}

/// Snapshot of cache counters since the last [`clear_cache`].
pub fn cache_stats() -> CacheStats {
    lock_cache().stats
}

fn cache_record_hit() {
    lock_cache().stats.hits += 1;
}

fn cache_record_miss() {
    lock_cache().stats.misses += 1;
}

fn cache_record_revalidation() {
    lock_cache().stats.revalidations += 1;
}

#[derive(Debug, Clone, Copy, Default)]
struct CacheControl {
    no_store: bool,
    no_cache: bool,
    max_age: Option<u64>,
    only_if_cached: bool,
}

fn split_cache_control(value: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut escaped = false;
    for c in value.chars() {
        if escaped {
            current.push(c);
            escaped = false;
        } else if quoted && c == '\\' {
            escaped = true;
        } else if c == '"' {
            quoted = !quoted;
            current.push(c);
        } else if c == ',' && !quoted {
            let token = current.trim();
            if !token.is_empty() {
                out.push(token.to_string());
            }
            current.clear();
        } else {
            current.push(c);
        }
    }
    let token = current.trim();
    if !token.is_empty() {
        out.push(token.to_string());
    }
    out
}

fn parse_cache_control(headers: &[(String, String)]) -> CacheControl {
    let mut cc = CacheControl::default();
    for (name, value) in headers {
        if !name.eq_ignore_ascii_case("cache-control") {
            continue;
        }
        for token in split_cache_control(value) {
            let (directive, arg) = match token.split_once('=') {
                Some((d, v)) => (
                    d.trim().to_ascii_lowercase(),
                    Some(v.trim().trim_matches('"').to_string()),
                ),
                None => (token.trim().to_ascii_lowercase(), None),
            };
            match directive.as_str() {
                "no-store" => cc.no_store = true,
                "no-cache" => cc.no_cache = true,
                "only-if-cached" => cc.only_if_cached = true,
                "max-age" => {
                    let secs = arg
                        .as_deref()
                        .and_then(|v| v.trim().parse::<u64>().ok())
                        .unwrap_or(0);
                    cc.max_age = Some(cc.max_age.map_or(secs, |old| old.min(secs)));
                }
                // s-maxage applies to shared caches only; ignore it here.
                _ => {}
            }
        }
    }
    cc
}

fn header_value<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.as_str())
}

fn set_header(headers: &mut Vec<(String, String)>, name: &str, value: &str) {
    headers.retain(|(k, _)| !k.eq_ignore_ascii_case(name));
    headers.push((name.to_ascii_lowercase(), value.to_string()));
}

fn has_header(headers: &[(String, String)], name: &str) -> bool {
    headers.iter().any(|(k, _)| k.eq_ignore_ascii_case(name))
}

fn cache_url_key(url: &Url) -> String {
    let mut key_url = url.clone();
    key_url.fragment = None;
    key_url.to_string()
}

fn effective_request_header(
    url: &Url,
    headers: &[(String, String)],
    name: &str,
) -> Option<String> {
    if let Some((_, value)) = headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
    {
        return Some(value.clone());
    }
    if name.eq_ignore_ascii_case("accept") {
        Some(DEFAULT_ACCEPT.to_string())
    } else if name.eq_ignore_ascii_case("accept-encoding") {
        Some(ACCEPT_ENCODING.to_string())
    } else if name.eq_ignore_ascii_case("user-agent") {
        Some(USER_AGENT.to_string())
    } else if name.eq_ignore_ascii_case("host") {
        Some(url.host_header())
    } else if name.eq_ignore_ascii_case("connection") {
        Some("close".to_string())
    } else {
        None
    }
}

fn is_cacheable_vary_name(name: &str) -> bool {
    matches!(
        name,
        "accept"
            | "accept-encoding"
            | "accept-language"
            | "accept-charset"
            | "user-agent"
            | "origin"
            | "referer"
    )
}

fn vary_values_for_response(
    url: &Url,
    request_headers: &[(String, String)],
    response_headers: &[(String, String)],
) -> Option<Vec<(String, String)>> {
    let mut names: Vec<String> = Vec::new();
    for (name, value) in response_headers {
        if !name.eq_ignore_ascii_case("vary") {
            continue;
        }
        for part in value.split(',') {
            let field = part.trim().to_ascii_lowercase();
            if field.is_empty() {
                continue;
            }
            if field == "*" || !is_cacheable_vary_name(&field) {
                return None;
            }
            if !names.iter().any(|n| n == &field) {
                names.push(field);
            }
        }
    }
    Some(
        names
            .into_iter()
            .map(|field| {
                let value = effective_request_header(url, request_headers, &field)
                    .unwrap_or_default();
                (field, value)
            })
            .collect(),
    )
}

fn vary_matches(
    entry: &CacheEntry,
    url: &Url,
    request_headers: &[(String, String)],
) -> bool {
    entry.vary.iter().all(|(field, expected)| {
        effective_request_header(url, request_headers, field).unwrap_or_default() == *expected
    })
}

fn same_vary(a: &[(String, String)], b: &[(String, String)]) -> bool {
    a.len() == b.len()
        && a.iter().all(|(name, value)| {
            b.iter()
                .any(|(n, v)| n.eq_ignore_ascii_case(name) && v == value)
        })
}

fn is_cacheable_status(status: u16) -> bool {
    matches!(status, 200 | 203 | 204 | 300 | 301 | 404 | 410)
}

#[derive(Debug, Clone, Copy)]
struct CacheMeta {
    initial_age: u64,
    freshness_lifetime: u64,
    no_cache: bool,
}

fn cache_meta_from_headers(
    headers: &[(String, String)],
    now: u64,
) -> Option<CacheMeta> {
    let cc = parse_cache_control(headers);
    if cc.no_store {
        return None;
    }
    if has_header(headers, "set-cookie") {
        return None;
    }
    let has_validator = header_value(headers, "etag")
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false)
        || header_value(headers, "last-modified")
            .map(|v| !v.trim().is_empty())
            .unwrap_or(false);

    let expires_header = header_value(headers, "expires");
    let expires = expires_header.and_then(parse_http_date);
    let date = header_value(headers, "date").and_then(parse_http_date);
    let age_header = header_value(headers, "age")
        .and_then(|v| v.trim().parse::<u64>().ok())
        .unwrap_or(0);
    let now_signed = now as i64;
    let apparent_age = date
        .map(|d| (now_signed - d).max(0) as u64)
        .unwrap_or(0);
    let initial_age = age_header.max(apparent_age);
    let freshness_lifetime = if let Some(max_age) = cc.max_age {
        max_age
    } else if expires_header.is_some() {
        expires
            .map(|exp| {
                let base = date.unwrap_or(now_signed);
                (exp - base).max(0) as u64
            })
            .unwrap_or(0)
    } else {
        0
    };

    // Conservative: require explicit freshness or a validator, and never
    // store entries that are already useless (stale with no validator).
    if !(cc.max_age.is_some() || expires_header.is_some() || has_validator || cc.no_cache) {
        return None;
    }
    if cc.no_cache && !has_validator {
        return None;
    }
    if !has_validator
        && (freshness_lifetime == 0 || initial_age >= freshness_lifetime)
    {
        return None;
    }

    Some(CacheMeta {
        initial_age,
        freshness_lifetime,
        no_cache: cc.no_cache,
    })
}

fn cache_entry_size(entry: &CacheEntry) -> usize {
    let header_bytes: usize = entry
        .headers
        .iter()
        .map(|(k, v)| k.len().saturating_add(v.len()).saturating_add(4))
        .sum();
    entry
        .url
        .len()
        .saturating_add(header_bytes)
        .saturating_add(entry.body.len())
        .saturating_add(128)
}

fn build_cache_entry(
    url: &Url,
    method: &str,
    request_headers: &[(String, String)],
    response: &HttpResponse,
    now: u64,
) -> Option<CacheEntry> {
    if !is_cacheable_status(response.status) {
        return None;
    }
    let meta = cache_meta_from_headers(&response.headers, now)?;
    let vary = vary_values_for_response(url, request_headers, &response.headers)?;
    let mut headers = response.headers.clone();
    headers.retain(|(k, _)| !k.eq_ignore_ascii_case("age"));
    let mut entry = CacheEntry {
        id: 0,
        url: cache_url_key(url),
        method: method.to_string(),
        status: response.status,
        reason: response.reason.clone(),
        headers,
        body: response.body.clone(),
        final_url: response.final_url.clone(),
        vary,
        stored_at: now,
        initial_age: meta.initial_age,
        freshness_lifetime: meta.freshness_lifetime,
        no_cache: meta.no_cache,
        size: 0,
        last_used: 0,
    };
    entry.size = cache_entry_size(&entry);
    if entry.size > MAX_CACHE_BYTES {
        return None;
    }
    Some(entry)
}

fn cache_lookup(
    url: &Url,
    method: &str,
    request_headers: &[(String, String)],
) -> Option<CacheEntry> {
    let key = cache_url_key(url);
    let mut state = lock_cache();
    let mut exact = None;
    let mut get_fallback = None;
    for (i, entry) in state.entries.iter().enumerate().rev() {
        if entry.url != key || !vary_matches(entry, url, request_headers) {
            continue;
        }
        if entry.method.eq_ignore_ascii_case(method) {
            exact = Some(i);
            break;
        }
        if method.eq_ignore_ascii_case("HEAD")
            && entry.method == "GET"
            && get_fallback.is_none()
        {
            get_fallback = Some(i);
        }
    }
    let idx = exact.or(get_fallback)?;
    state.clock += 1;
    let clock = state.clock;
    let entry = &mut state.entries[idx];
    entry.last_used = clock;
    Some(entry.clone())
}

fn cache_put(entry: CacheEntry, replace_id: Option<u64>) {
    let mut state = lock_cache();
    if let Some(id) = replace_id {
        if let Some(pos) = state.entries.iter().position(|e| e.id == id) {
            let removed = state.entries.remove(pos);
            state.bytes = state.bytes.saturating_sub(removed.size);
        }
    }
    if entry.size > MAX_CACHE_BYTES {
        return;
    }
    let key_url = entry.url.clone();
    let method = entry.method.clone();
    let vary = entry.vary.clone();
    let mut i = 0;
    while i < state.entries.len() {
        let duplicate = state.entries[i].url == key_url
            && state.entries[i].method == method
            && same_vary(&state.entries[i].vary, &vary);
        if duplicate {
            let removed = state.entries.remove(i);
            state.bytes = state.bytes.saturating_sub(removed.size);
        } else {
            i += 1;
        }
    }
    let mut entry = entry;
    state.next_id += 1;
    entry.id = state.next_id;
    state.clock += 1;
    entry.last_used = state.clock;
    state.bytes = state.bytes.saturating_add(entry.size);
    state.entries.push(entry);
    state.stats.stores += 1;
    while state.entries.len() > MAX_CACHE_ENTRIES || state.bytes > MAX_CACHE_BYTES {
        let Some((idx, _)) = state
            .entries
            .iter()
            .enumerate()
            .min_by_key(|(_, e)| (e.last_used, e.id))
        else {
            break;
        };
        let removed = state.entries.remove(idx);
        state.bytes = state.bytes.saturating_sub(removed.size);
        state.stats.evictions += 1;
    }
}

fn cache_remove_id(id: u64) {
    let mut state = lock_cache();
    if let Some(pos) = state.entries.iter().position(|e| e.id == id) {
        let removed = state.entries.remove(pos);
        state.bytes = state.bytes.saturating_sub(removed.size);
    }
}

fn cache_invalidate_url(url: &Url) {
    let key = cache_url_key(url);
    let mut state = lock_cache();
    let mut i = 0;
    while i < state.entries.len() {
        if state.entries[i].url == key {
            let removed = state.entries.remove(i);
            state.bytes = state.bytes.saturating_sub(removed.size);
        } else {
            i += 1;
        }
    }
}

fn cache_eligible_request(
    url: &Url,
    method: &str,
    headers: &[(String, String)],
    body: &[u8],
) -> bool {
    if !(method.eq_ignore_ascii_case("GET") || method.eq_ignore_ascii_case("HEAD")) {
        return false;
    }
    if !matches!(url.scheme.as_str(), "http" | "https") {
        return false;
    }
    if !body.is_empty() {
        return false;
    }
    if !url.username.is_empty() || url.password.is_some() {
        return false;
    }
    const BYPASS_HEADERS: &[&str] = &[
        "authorization",
        "proxy-authorization",
        "cookie",
        "range",
        "if-match",
        "if-none-match",
        "if-modified-since",
        "if-unmodified-since",
        "if-range",
    ];
    if BYPASS_HEADERS.iter().any(|name| has_header(headers, name)) {
        return false;
    }
    if cookie_header_for(url).is_some() {
        return false;
    }
    true
}

fn entry_is_usable_fresh(entry: &CacheEntry, request_cc: &CacheControl, now: u64) -> bool {
    if request_cc.no_cache {
        return false;
    }
    if request_cc.max_age == Some(0) {
        return false;
    }
    if !entry.is_fresh(now) {
        return false;
    }
    if let Some(max_age) = request_cc.max_age {
        if entry.current_age(now) > max_age {
            return false;
        }
    }
    true
}

fn with_validators(
    request_headers: &[(String, String)],
    entry: &CacheEntry,
) -> Vec<(String, String)> {
    let mut headers = request_headers.to_vec();
    if !has_header(&headers, "if-none-match") {
        if let Some(etag) = header_value(&entry.headers, "etag") {
            if !etag.trim().is_empty() {
                headers.push(("If-None-Match".to_string(), etag.to_string()));
            }
        }
    }
    if !has_header(&headers, "if-modified-since") {
        if let Some(last_modified) = header_value(&entry.headers, "last-modified") {
            if !last_modified.trim().is_empty() {
                headers.push((
                    "If-Modified-Since".to_string(),
                    last_modified.to_string(),
                ));
            }
        }
    }
    headers
}

fn merge_304_headers(
    old_headers: &[(String, String)],
    update_headers: &[(String, String)],
) -> Vec<(String, String)> {
    const SKIP: &[&str] = &[
        "connection",
        "keep-alive",
        "proxy-authenticate",
        "proxy-authorization",
        "te",
        "trailer",
        "transfer-encoding",
        "upgrade",
        "content-length",
        "content-encoding",
        "set-cookie",
    ];
    let mut merged = old_headers.to_vec();
    let mut replaced: Vec<String> = Vec::new();
    for (name, _) in update_headers {
        let lname = name.to_ascii_lowercase();
        if SKIP.iter().any(|s| *s == lname) {
            continue;
        }
        if !replaced.iter().any(|n| n == &lname) {
            replaced.push(lname);
        }
    }
    merged.retain(|(k, _)| !replaced.iter().any(|n| k.eq_ignore_ascii_case(n)));
    for (name, value) in update_headers {
        let lname = name.to_ascii_lowercase();
        if SKIP.iter().any(|s| *s == lname) {
            continue;
        }
        merged.push((lname, value.clone()));
    }
    merged
}

fn cached_http_response(entry: &CacheEntry, method: &str, now: u64) -> HttpResponse {
    let mut headers = entry.headers.clone();
    set_header(&mut headers, "age", &entry.current_age(now).to_string());
    let body = if method.eq_ignore_ascii_case("HEAD") {
        Vec::new()
    } else {
        entry.body.clone()
    };
    HttpResponse {
        status: entry.status,
        reason: entry.reason.clone(),
        headers,
        body,
        final_url: entry.final_url.clone(),
    }
}

fn merged_cached_response(
    entry: &CacheEntry,
    method: &str,
    merged_headers: &[(String, String)],
    age: u64,
) -> HttpResponse {
    let mut headers = merged_headers.to_vec();
    set_header(&mut headers, "age", &age.to_string());
    let body = if method.eq_ignore_ascii_case("HEAD") {
        Vec::new()
    } else {
        entry.body.clone()
    };
    HttpResponse {
        status: entry.status,
        reason: entry.reason.clone(),
        headers,
        body,
        final_url: entry.final_url.clone(),
    }
}

fn store_response_if_cacheable(
    url: &Url,
    method: &str,
    request_headers: &[(String, String)],
    response: &HttpResponse,
    now: u64,
    replace_id: Option<u64>,
) -> bool {
    if let Some(entry) = build_cache_entry(url, method, request_headers, response, now) {
        cache_put(entry, replace_id);
        true
    } else {
        if let Some(id) = replace_id {
            cache_remove_id(id);
        }
        false
    }
}

fn fetch_with_cache(
    url: &Url,
    method: &str,
    caller_headers: &[(String, String)],
    body: &[u8],
    deadline: Instant,
    alive: Option<&AtomicBool>,
    cookie_policy: &CookiePolicy,
) -> Result<HttpResponse, NetError> {
    check_cancelled(alive)?;
    if Instant::now() >= deadline {
        return Err(NetError::Io("request timed out".to_string()));
    }
    if !cache_eligible_request(url, method, caller_headers, body) {
        let response = fetch_once(
            url,
            method,
            caller_headers,
            body,
            deadline,
            alive,
            cookie_policy,
        )?;
        let is_unsafe_method = method.eq_ignore_ascii_case("POST")
            || method.eq_ignore_ascii_case("PUT")
            || method.eq_ignore_ascii_case("DELETE")
            || method.eq_ignore_ascii_case("PATCH");
        if is_unsafe_method
            && matches!(url.scheme.as_str(), "http" | "https")
            && (200..400).contains(&response.status)
        {
            cache_invalidate_url(url);
        }
        return Ok(response);
    }
    let request_cc = parse_cache_control(caller_headers);
    if request_cc.no_store {
        // Do not use or populate the cache for this request.
        return fetch_once(
            url,
            method,
            caller_headers,
            body,
            deadline,
            alive,
            cookie_policy,
        );
    }

    let now = now_unix();
    let Some(entry) = cache_lookup(url, method, caller_headers) else {
        if request_cc.only_if_cached {
            return Err(NetError::Io(
                "only-if-cached: no cached response available".to_string(),
            ));
        }
        cache_record_miss();
        let response = fetch_once(
            url,
            method,
            caller_headers,
            body,
            deadline,
            alive,
            cookie_policy,
        )?;
        let completed_at = now_unix();
        store_response_if_cacheable(
            url,
            method,
            caller_headers,
            &response,
            completed_at,
            None,
        );
        return Ok(response);
    };

    if entry_is_usable_fresh(&entry, &request_cc, now) {
        cache_record_hit();
        return Ok(cached_http_response(&entry, method, now));
    }
    if request_cc.only_if_cached {
        return Err(NetError::Io(
            "only-if-cached: no fresh cached response available".to_string(),
        ));
    }

    let conditional_headers = with_validators(caller_headers, &entry);
    let sent_conditionals = conditional_headers.len() != caller_headers.len();
    if sent_conditionals {
        cache_record_revalidation();
    }
    let response = fetch_once(
        url,
        method,
        &conditional_headers,
        body,
        deadline,
        alive,
        cookie_policy,
    )?;
    let completed_at = now_unix();

    if response.status == 304 && sent_conditionals {
        let merged_headers = merge_304_headers(&entry.headers, &response.headers);
        let update_has_set_cookie = has_header(&response.headers, "set-cookie");
        let updated = if update_has_set_cookie {
            None
        } else {
            match (
                cache_meta_from_headers(&merged_headers, completed_at),
                vary_values_for_response(url, caller_headers, &merged_headers),
            ) {
                (Some(meta), Some(vary)) => {
                    let mut headers = merged_headers.clone();
                    headers.retain(|(k, _)| !k.eq_ignore_ascii_case("age"));
                    let mut new_entry = CacheEntry {
                        id: 0,
                        url: entry.url.clone(),
                        method: entry.method.clone(),
                        status: entry.status,
                        reason: entry.reason.clone(),
                        headers,
                        body: entry.body.clone(),
                        final_url: entry.final_url.clone(),
                        vary,
                        stored_at: completed_at,
                        initial_age: meta.initial_age,
                        freshness_lifetime: meta.freshness_lifetime,
                        no_cache: meta.no_cache,
                        size: 0,
                        last_used: 0,
                    };
                    new_entry.size = cache_entry_size(&new_entry);
                    if new_entry.size <= MAX_CACHE_BYTES {
                        Some(new_entry)
                    } else {
                        None
                    }
                }
                _ => None,
            }
        };
        let age = if let Some(new_entry) = updated {
            let age = new_entry.initial_age;
            cache_put(new_entry, Some(entry.id));
            age
        } else {
            cache_remove_id(entry.id);
            entry.current_age(completed_at)
        };
        return Ok(merged_cached_response(
            &entry,
            method,
            &merged_headers,
            age,
        ));
    }

    let replace_id = if entry.method.eq_ignore_ascii_case(method) {
        Some(entry.id)
    } else {
        None
    };
    store_response_if_cacheable(
        url,
        method,
        caller_headers,
        &response,
        completed_at,
        replace_id,
    );
    Ok(response)
}

/// A fully specified HTTP request for [`fetch_request`].
///
/// `fetch`/`fetch_with`/`fetch_cancellable` remain GET-only conveniences.
#[derive(Debug, Clone)]
pub struct HttpRequest {
    pub url: Url,
    pub method: String,
    /// Extra request headers. They override the built-in defaults
    /// (`Host`, `User-Agent`, `Accept`, `Accept-Encoding`, `Connection`,
    /// `Cookie`) case-insensitively.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub timeout: Duration,
    pub max_redirects: usize,
    /// Whether redirect responses are followed automatically. When false the
    /// first redirect response is returned as-is (used by fetch redirect modes).
    pub follow_redirects: bool,
    /// Cookie selection policy applied on every redirect hop.
    pub cookie_policy: CookiePolicy,
}

impl HttpRequest {
    pub fn new(url: Url, method: &str) -> Self {
        Self {
            url,
            method: method.to_string(),
            headers: Vec::new(),
            body: Vec::new(),
            timeout: DEFAULT_TIMEOUT,
            max_redirects: MAX_REDIRECTS,
            follow_redirects: true,
            cookie_policy: CookiePolicy::Unrestricted,
        }
    }

    pub fn cookie_policy(mut self, policy: CookiePolicy) -> Self {
        self.cookie_policy = policy;
        self
    }

    pub fn get(url: Url) -> Self {
        Self::new(url, "GET")
    }

    pub fn header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_string(), value.to_string()));
        self
    }

    pub fn body(mut self, body: impl Into<Vec<u8>>) -> Self {
        self.body = body.into();
        self
    }

    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    pub fn max_redirects(mut self, max_redirects: usize) -> Self {
        self.max_redirects = max_redirects;
        self
    }

    pub fn follow_redirects(mut self, follow: bool) -> Self {
        self.follow_redirects = follow;
        self
    }
}

fn is_token_char(b: u8) -> bool {
    b.is_ascii_alphanumeric()
        || matches!(
            b,
            b'!' | b'#'
                | b'$'
                | b'%'
                | b'&'
                | b'\''
                | b'*'
                | b'+'
                | b'-'
                | b'.'
                | b'^'
                | b'_'
                | b'`'
                | b'|'
                | b'~'
        )
}

fn normalize_method(method: &str) -> Result<String, NetError> {
    let method = method.trim();
    if method.is_empty() || !method.bytes().all(is_token_char) {
        return Err(NetError::InvalidUrl(format!(
            "invalid HTTP method '{method}'"
        )));
    }
    Ok(method.to_ascii_uppercase())
}

fn validate_headers(headers: &[(String, String)]) -> Result<Vec<(String, String)>, NetError> {
    let mut out = Vec::with_capacity(headers.len());
    for (name, value) in headers {
        let name = name.trim();
        if name.is_empty() || !name.bytes().all(is_token_char) {
            return Err(NetError::InvalidUrl(format!(
                "invalid HTTP header name '{name}'"
            )));
        }
        if value
            .bytes()
            .any(|b| b == b'\r' || b == b'\n' || (b < 0x20 && b != b'\t') || b == 0x7f)
        {
            return Err(NetError::InvalidUrl(format!(
                "invalid HTTP header value for '{name}'"
            )));
        }
        out.push((name.to_string(), value.clone()));
    }
    Ok(out)
}

fn strip_body_headers(headers: &mut Vec<(String, String)>) {
    headers.retain(|(name, _)| {
        !(name.eq_ignore_ascii_case("content-type")
            || name.eq_ignore_ascii_case("content-length")
            || name.eq_ignore_ascii_case("content-encoding"))
    });
}

/// Send an arbitrary HTTP request, following redirects and decoding the
/// response body. Aborts between reads/redirects when `alive` becomes false.
pub fn fetch_request(
    req: &HttpRequest,
    alive: Option<&AtomicBool>,
) -> Result<HttpResponse, NetError> {
    let mut method = normalize_method(&req.method)?;
    let mut body = req.body.clone();
    if body.len() > MAX_REQUEST_BODY {
        return Err(NetError::InvalidUrl(format!(
            "request body too large ({} bytes, limit {})",
            body.len(),
            MAX_REQUEST_BODY
        )));
    }
    let mut headers = validate_headers(&req.headers)?;
    let deadline = Instant::now() + req.timeout;
    let mut current = req.url.clone();

    for _ in 0..=req.max_redirects {
        check_cancelled(alive)?;
        let response = fetch_with_cache(
            &current,
            &method,
            &headers,
            &body,
            deadline,
            alive,
            &req.cookie_policy,
        )?;
        if matches!(response.status, 301 | 302 | 303 | 307 | 308) && req.follow_redirects {
            if let Some(location) = response.header("location") {
                let next = current
                    .join(location.trim())
                    .map_err(|e| NetError::InvalidUrl(e.to_string()))?;
                if !matches!(next.scheme.as_str(), "http" | "https") {
                    return Err(NetError::UnsupportedScheme(next.scheme));
                }
                match response.status {
                    303 => {
                        if method != "HEAD" {
                            method = "GET".to_string();
                            body.clear();
                            strip_body_headers(&mut headers);
                        }
                    }
                    301 | 302 => {
                        if method == "POST" {
                            method = "GET".to_string();
                            body.clear();
                            strip_body_headers(&mut headers);
                        }
                    }
                    // 307/308 preserve method, body and headers.
                    _ => {}
                }
                current = next;
                continue;
            }
        }
        return Ok(response);
    }

    Err(NetError::TooManyRedirects)
}

/// Convenience wrapper around [`fetch_request`] taking borrowed arguments.
pub fn fetch_with_options(
    url: &Url,
    method: &str,
    headers: &[(&str, &str)],
    body: &[u8],
    timeout: Duration,
    alive: Option<&AtomicBool>,
) -> Result<HttpResponse, NetError> {
    let req = HttpRequest {
        url: url.clone(),
        method: method.to_string(),
        headers: headers
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        body: body.to_vec(),
        timeout,
        max_redirects: MAX_REDIRECTS,
        follow_redirects: true,
        cookie_policy: CookiePolicy::Unrestricted,
    };
    fetch_request(&req, alive)
}

/// GET a URL, following redirects and building a complete response.
pub fn fetch(url: &Url) -> Result<HttpResponse, NetError> {
    fetch_with(url, DEFAULT_TIMEOUT, MAX_REDIRECTS)
}

/// GET a URL with an explicit timeout and redirect cap.
pub fn fetch_with(
    url: &Url,
    timeout: Duration,
    max_redirects: usize,
) -> Result<HttpResponse, NetError> {
    fetch_with_cancellable(url, timeout, max_redirects, None)
}

/// GET a URL, aborting promptly between reads/redirects when `alive` becomes
/// false (e.g. when a tab is closed).
pub fn fetch_cancellable(
    url: &Url,
    timeout: Duration,
    alive: &AtomicBool,
) -> Result<HttpResponse, NetError> {
    fetch_with_cancellable(url, timeout, MAX_REDIRECTS, Some(alive))
}

/// GET a URL with an explicit timeout, redirect cap and optional cancellation flag.
pub fn fetch_with_cancellable(
    url: &Url,
    timeout: Duration,
    max_redirects: usize,
    alive: Option<&AtomicBool>,
) -> Result<HttpResponse, NetError> {
    let req = HttpRequest {
        url: url.clone(),
        method: "GET".to_string(),
        headers: Vec::new(),
        body: Vec::new(),
        timeout,
        max_redirects,
        follow_redirects: true,
        cookie_policy: CookiePolicy::Unrestricted,
    };
    fetch_request(&req, alive)
}

#[allow(deprecated)]
fn tls_config() -> Arc<rustls::ClientConfig> {
    static CONFIG: OnceLock<Arc<rustls::ClientConfig>> = OnceLock::new();
    CONFIG
        .get_or_init(|| {
            let _ = rustls::crypto::ring::default_provider().install_default();
            let mut roots = rustls::RootCertStore::empty();
            roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
            Arc::new(
                rustls::ClientConfig::builder()
                    .with_root_certificates(roots)
                    .with_no_client_auth(),
            )
        })
        .clone()
}

fn read_to_end<R: Read>(
    reader: &mut R,
    deadline: Instant,
    alive: Option<&AtomicBool>,
) -> Result<Vec<u8>, NetError> {
    let mut raw = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        check_cancelled(alive)?;
        if Instant::now() >= deadline {
            return Err(NetError::Io("request timed out".to_string()));
        }
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                raw.extend_from_slice(&buf[..n]);
                if raw.len() > MAX_RESPONSE_SIZE {
                    return Err(NetError::BadResponse("response too large".to_string()));
                }
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) if e.kind() == ErrorKind::UnexpectedEof => break,
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                // Short read timeout slice: re-check cancellation/deadline and retry.
                continue;
            }
            Err(e) => return Err(NetError::Io(e.to_string())),
        }
    }
    Ok(raw)
}

fn build_request(
    url: &Url,
    method: &str,
    caller_headers: &[(String, String)],
    body: &[u8],
    cookie_policy: &CookiePolicy,
) -> Vec<u8> {
    // Never let a caller-supplied Cookie header defeat an explicit omit policy.
    let caller_headers: Vec<(String, String)> =
        if matches!(cookie_policy, CookiePolicy::Omit) {
            caller_headers
                .iter()
                .filter(|(k, _)| !k.eq_ignore_ascii_case("cookie"))
                .cloned()
                .collect()
        } else {
            caller_headers.to_vec()
        };
    let mut defaults: Vec<(String, String)> = vec![
        ("Host".to_string(), url.host_header()),
        ("User-Agent".to_string(), USER_AGENT.to_string()),
        ("Accept".to_string(), DEFAULT_ACCEPT.to_string()),
        ("Accept-Encoding".to_string(), ACCEPT_ENCODING.to_string()),
        ("Connection".to_string(), "close".to_string()),
    ];
    if let Some(cookie_header) = cookie_header_for_policy(url, cookie_policy) {
        defaults.push(("Cookie".to_string(), cookie_header));
    }

    // Caller headers override same-named defaults; extras are appended.
    let mut headers: Vec<(String, String)> = Vec::new();
    for (name, value) in &defaults {
        if let Some((_, override_value)) = caller_headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
        {
            headers.push((name.clone(), override_value.clone()));
        } else {
            headers.push((name.clone(), value.clone()));
        }
    }
    for (name, value) in &caller_headers {
        if !defaults.iter().any(|(d, _)| d.eq_ignore_ascii_case(name)) {
            headers.push((name.clone(), value.clone()));
        }
    }

    let sends_length = !body.is_empty() || matches!(method, "POST" | "PUT" | "PATCH");
    if sends_length {
        let len_value = body.len().to_string();
        let mut found = false;
        for (name, value) in headers.iter_mut() {
            if name.eq_ignore_ascii_case("content-length") {
                *value = len_value.clone();
                found = true;
            }
        }
        if !found {
            headers.push(("Content-Length".to_string(), len_value));
        }
    }

    let mut out = Vec::with_capacity(256 + body.len());
    out.extend_from_slice(
        format!("{} {} HTTP/1.1\r\n", method, url.request_target()).as_bytes(),
    );
    for (name, value) in &headers {
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(b": ");
        out.extend_from_slice(value.as_bytes());
        out.extend_from_slice(b"\r\n");
    }
    out.extend_from_slice(b"\r\n");
    out.extend_from_slice(body);
    out
}

fn fetch_once(
    url: &Url,
    method: &str,
    caller_headers: &[(String, String)],
    body: &[u8],
    deadline: Instant,
    alive: Option<&AtomicBool>,
    cookie_policy: &CookiePolicy,
) -> Result<HttpResponse, NetError> {
    check_cancelled(alive)?;
    let is_https = match url.scheme.as_str() {
        "http" => false,
        "https" => true,
        other => return Err(NetError::UnsupportedScheme(other.to_string())),
    };
    let now = Instant::now();
    if now >= deadline {
        return Err(NetError::Io("request timed out".to_string()));
    }

    let connect_host = url
        .host
        .strip_prefix('[')
        .and_then(|h| h.strip_suffix(']'))
        .unwrap_or(&url.host);
    let port = url.effective_port().unwrap_or(if is_https { 443 } else { 80 });

    let addrs: Vec<_> = (connect_host, port)
        .to_socket_addrs()
        .map_err(|e| NetError::Dns(e.to_string()))?
        .collect();
    if addrs.is_empty() {
        return Err(NetError::Dns(format!("no addresses for {}", url.host)));
    }

    let mut stream = None;
    let mut last_err = String::new();
    for addr in addrs {
        check_cancelled(alive)?;
        let attempt_timeout = deadline.saturating_duration_since(Instant::now());
        if attempt_timeout.is_zero() {
            break;
        }
        match TcpStream::connect_timeout(&addr, attempt_timeout) {
            Ok(s) => {
                stream = Some(s);
                break;
            }
            Err(e) => last_err = e.to_string(),
        }
    }
    let stream = stream.ok_or_else(|| NetError::Connect(last_err))?;

    let remaining = deadline.saturating_duration_since(Instant::now());
    if remaining.is_zero() {
        return Err(NetError::Io("request timed out".to_string()));
    }
    stream
        .set_read_timeout(Some(remaining))
        .and_then(|_| stream.set_write_timeout(Some(remaining)))
        .map_err(|e| NetError::Io(e.to_string()))?;
    // During the body read (after the request/TLS handshake), use short read
    // slots when cancellable so a closed tab is noticed promptly.
    let read_timeout = if alive.is_some() {
        remaining.min(Duration::from_millis(250))
    } else {
        remaining
    };

    let request = build_request(url, method, caller_headers, body, cookie_policy);

    let raw = if is_https {
        let server_name = ServerName::try_from(connect_host.to_owned())
            .map_err(|e| NetError::InvalidUrl(format!("invalid TLS host name: {e}")))?;
        let conn = rustls::ClientConnection::new(tls_config(), server_name)
            .map_err(|e| NetError::Connect(format!("TLS setup failed: {e}")))?;
        let mut tls = rustls::StreamOwned::new(conn, stream);
        tls.write_all(&request)
            .and_then(|_| tls.flush())
            .map_err(|e| NetError::Connect(format!("TLS handshake failed: {e}")))?;
        tls.sock
            .set_read_timeout(Some(read_timeout))
            .map_err(|e| NetError::Io(e.to_string()))?;
        read_to_end(&mut tls, deadline, alive)?
    } else {
        let mut stream = stream;
        stream
            .write_all(&request)
            .and_then(|_| stream.flush())
            .map_err(|e| NetError::Io(e.to_string()))?;
        stream
            .set_read_timeout(Some(read_timeout))
            .map_err(|e| NetError::Io(e.to_string()))?;
        read_to_end(&mut stream, deadline, alive)?
    };

    let (status, reason, headers, body) = parse_response_for_method(&raw, method)?;
    for (name, value) in &headers {
        if name == "set-cookie" {
            store_set_cookie(url, value);
        }
    }
    Ok(HttpResponse {
        status,
        reason,
        headers,
        body,
        final_url: url.clone(),
    })
}

type ParsedResponse = (u16, String, Vec<(String, String)>, Vec<u8>);

#[cfg_attr(not(test), allow(dead_code))]
fn parse_response(raw: &[u8]) -> Result<ParsedResponse, NetError> {
    parse_response_for_method(raw, "GET")
}

fn parse_response_for_method(
    raw: &[u8],
    method: &str,
) -> Result<ParsedResponse, NetError> {
    let is_head = method.eq_ignore_ascii_case("HEAD");
    let mut rest = raw;
    let (status, reason, mut headers, body_raw) = loop {
        let header_end = find_bytes(rest, b"\r\n\r\n")
            .ok_or_else(|| NetError::BadResponse("missing header terminator".to_string()))?;
        let head = String::from_utf8_lossy(&rest[..header_end]);
        let mut lines = head.split("\r\n");
        let status_line = lines
            .next()
            .ok_or_else(|| NetError::BadResponse("empty response".to_string()))?;
        let mut parts = status_line.splitn(3, ' ');
        let version = parts.next().unwrap_or("");
        if !version.starts_with("HTTP/") {
            return Err(NetError::BadResponse(format!(
                "unexpected status line '{status_line}'"
            )));
        }
        let status: u16 = parts
            .next()
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| NetError::BadResponse("invalid status code".to_string()))?;
        let reason = parts.next().unwrap_or("").to_string();

        let mut headers = Vec::new();
        for line in lines {
            if line.is_empty() {
                continue;
            }
            if let Some((name, value)) = line.split_once(':') {
                headers.push((name.trim().to_ascii_lowercase(), value.trim().to_string()));
            }
        }

        let body_raw = &rest[header_end + 4..];
        // Skip 1xx interim responses (e.g. 100 Continue) and parse the final
        // response that follows. 101 Switching Protocols is treated as final.
        if (100..200).contains(&status) && status != 101 {
            if body_raw.is_empty() {
                return Err(NetError::BadResponse(
                    "interim 1xx response without a final response".to_string(),
                ));
            }
            rest = body_raw;
            continue;
        }
        break (status, reason, headers, body_raw);
    };

    let chunked = headers
        .iter()
        .any(|(k, v)| k == "transfer-encoding" && v.to_ascii_lowercase().contains("chunked"));
    // 1xx/204/304 responses and HEAD never carry a body.
    let mut body = if is_head || status == 204 || status == 304 || (100..200).contains(&status) {
        Vec::new()
    } else if chunked {
        // Transfer-Encoding takes precedence; Content-Length is ignored.
        decode_chunked(body_raw)?
    } else {
        let mut content_length: Option<usize> = None;
        for (_, value) in headers.iter().filter(|(k, _)| k == "content-length") {
            for part in value.split(',') {
                let part = part.trim();
                if part.is_empty() {
                    continue;
                }
                let len = part.parse::<usize>().map_err(|_| {
                    NetError::BadResponse(format!("invalid Content-Length '{part}'"))
                })?;
                if let Some(previous) = content_length {
                    if previous != len {
                        return Err(NetError::BadResponse(
                            "conflicting Content-Length headers".to_string(),
                        ));
                    }
                } else {
                    content_length = Some(len);
                }
            }
        }
        if let Some(len) = content_length {
            if len > MAX_RESPONSE_SIZE {
                return Err(NetError::BadResponse(
                    "response body too large".to_string(),
                ));
            }
            if body_raw.len() < len {
                return Err(NetError::BadResponse(format!(
                    "truncated body: Content-Length is {len} bytes but only {} were received",
                    body_raw.len()
                )));
            }
            body_raw[..len].to_vec()
        } else {
            body_raw.to_vec()
        }
    };

    if body.len() > MAX_RESPONSE_SIZE {
        return Err(NetError::BadResponse(
            "response body too large".to_string(),
        ));
    }

    if !is_head && status != 204 && status != 304 && !(100..200).contains(&status) {
        let encodings = content_encodings(&headers)?;
        if !encodings.is_empty() {
            let decoded = decode_content_encoding(&body, &encodings)?;
            let original_encoding = headers
                .iter()
                .filter(|(k, _)| k == "content-encoding")
                .map(|(_, v)| v.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            let original_length = headers
                .iter()
                .find(|(k, _)| k == "content-length")
                .map(|(_, v)| v.clone());
            headers.retain(|(k, _)| k != "content-encoding" && k != "content-length");
            headers.push(("x-original-content-encoding".to_string(), original_encoding));
            if let Some(len) = original_length {
                headers.push(("x-original-content-length".to_string(), len));
            }
            headers.push(("content-length".to_string(), decoded.len().to_string()));
            body = decoded;
        }
        if chunked {
            headers.retain(|(k, _)| k != "transfer-encoding");
            if encodings.is_empty() {
                let len = body.len().to_string();
                for (k, v) in headers.iter_mut() {
                    if k == "content-length" {
                        *v = len.clone();
                    }
                }
            }
        }
    }

    Ok((status, reason, headers, body))
}

fn content_encodings(headers: &[(String, String)]) -> Result<Vec<String>, NetError> {
    let mut out = Vec::new();
    for (_, value) in headers.iter().filter(|(k, _)| k == "content-encoding") {
        for token in value.split(',') {
            let token = token.trim().to_ascii_lowercase();
            if token.is_empty() || token == "identity" {
                continue;
            }
            match token.as_str() {
                "gzip" | "x-gzip" | "deflate" | "br" => out.push(token),
                other => {
                    return Err(NetError::BadResponse(format!(
                        "unsupported content-encoding '{other}'"
                    )));
                }
            }
        }
    }
    Ok(out)
}

fn read_decompressed<R: Read>(mut reader: R, label: &str) -> Result<Vec<u8>, NetError> {
    let mut out = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if out.len() + n > MAX_DECOMPRESSED_SIZE {
                    return Err(NetError::BadResponse(format!(
                        "decompressed {label} response too large (limit {MAX_DECOMPRESSED_SIZE} bytes)"
                    )));
                }
                out.extend_from_slice(&buf[..n]);
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => {
                return Err(NetError::BadResponse(format!(
                    "invalid {label} content encoding: {e}"
                )));
            }
        }
    }
    Ok(out)
}

fn decode_one_encoding(data: &[u8], encoding: &str) -> Result<Vec<u8>, NetError> {
    match encoding {
        "gzip" | "x-gzip" => {
            let decoder = MultiGzDecoder::new(Cursor::new(data));
            read_decompressed(decoder, "gzip")
        }
        "deflate" => {
            // RFC 7230 specifies zlib-wrapped deflate, but some servers send
            // raw deflate streams; accept either.
            let decoder = ZlibDecoder::new(Cursor::new(data));
            match read_decompressed(decoder, "deflate") {
                Ok(out) => Ok(out),
                Err(zlib_err) => {
                    let raw = DeflateDecoder::new(Cursor::new(data));
                    match read_decompressed(raw, "deflate") {
                        Ok(out) => Ok(out),
                        Err(_) => Err(zlib_err),
                    }
                }
            }
        }
        "br" => {
            let decoder = BrotliDecoder::new(Cursor::new(data), 4096);
            read_decompressed(decoder, "brotli")
        }
        other => Err(NetError::BadResponse(format!(
            "unsupported content-encoding '{other}'"
        ))),
    }
}

fn decode_content_encoding(data: &[u8], encodings: &[String]) -> Result<Vec<u8>, NetError> {
    let mut current = data.to_vec();
    // Encodings are listed in the order they were applied, so undo them in
    // reverse order (e.g. "gzip, br" means gzip first, then brotli).
    for encoding in encodings.iter().rev() {
        current = decode_one_encoding(&current, encoding)?;
    }
    Ok(current)
}

fn decode_chunked(data: &[u8]) -> Result<Vec<u8>, NetError> {
    let mut out = Vec::new();
    let mut i = 0;
    loop {
        let line_end = find_bytes(&data[i..], b"\r\n")
            .map(|rel| i + rel)
            .ok_or_else(|| NetError::BadResponse("truncated chunk header".to_string()))?;
        let line = std::str::from_utf8(&data[i..line_end])
            .map_err(|_| NetError::BadResponse("invalid chunk header".to_string()))?;
        let size_hex = line.split(';').next().unwrap_or("").trim();
        let size = usize::from_str_radix(size_hex, 16)
            .map_err(|_| NetError::BadResponse(format!("bad chunk size '{size_hex}'")))?;
        i = line_end + 2;
        if size == 0 {
            break;
        }
        if i + size > data.len() {
            return Err(NetError::BadResponse("truncated chunk data".to_string()));
        }
        out.extend_from_slice(&data[i..i + size]);
        i += size;
        if data.get(i..i + 2) == Some(b"\r\n") {
            i += 2;
        }
    }
    Ok(out)
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;

    fn serve(responses: Vec<Vec<u8>>) -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        thread::spawn(move || {
            for response in responses {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buf = [0u8; 2048];
                let _ = stream.read(&mut buf);
                stream.write_all(&response).unwrap();
                let _ = stream.flush();
            }
        });
        port
    }

    #[test]
    fn fetches_simple_http_page() {
        let body = "<h1>Hello, Foren</h1>";
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        let port = serve(vec![response.into_bytes()]);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/index.html")).unwrap();
        let res = fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(res.status, 200);
        assert_eq!(res.reason, "OK");
        assert_eq!(res.body_text(), body);
        assert_eq!(res.header("content-type"), Some("text/html"));
        assert_eq!(res.final_url.to_string(), url.to_string());
    }

    #[test]
    fn decodes_chunked_body() {
        let response = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n7\r\n, world\r\n0\r\n\r\n";
        let port = serve(vec![response.to_vec()]);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap();
        let res = fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(res.body_text(), "hello, world");
    }

    #[test]
    fn follows_redirect() {
        let first = b"HTTP/1.1 302 Found\r\nLocation: /final?q=1\r\nContent-Length: 0\r\n\r\n".to_vec();
        let second = b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nfinal".to_vec();
        let port = serve(vec![first, second]);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/start")).unwrap();
        let res = fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(res.status, 200);
        assert_eq!(res.body_text(), "final");
        assert_eq!(
            res.final_url.to_string(),
            format!("http://127.0.0.1:{port}/final?q=1")
        );
    }

    #[test]
    fn refuses_unsupported_schemes() {
        let url = Url::parse("ftp://example.com/").unwrap();
        assert_eq!(
            fetch_with(&url, Duration::from_secs(1), 1).unwrap_err(),
            NetError::UnsupportedScheme("ftp".to_string())
        );
    }

    /// Live network test: run with `cargo test -p foren-core -- --ignored`.
    #[test]
    #[ignore]
    fn fetches_https_example_com() {
        let url = Url::parse("https://example.com/").unwrap();
        let res = fetch_with(&url, Duration::from_secs(15), 3).unwrap();
        assert_eq!(res.status, 200);
        assert!(res.body_text().contains("Example Domain"));
    }

    #[test]
    fn parses_status_and_headers() {
        let raw = b"HTTP/1.1 404 Not Found\r\nContent-Length: 4\r\nX-Test: yes\r\n\r\nnope";
        let (status, reason, headers, body) = parse_response(raw).unwrap();
        assert_eq!(status, 404);
        assert_eq!(reason, "Not Found");
        assert_eq!(headers.len(), 2);
        assert_eq!(body, b"nope");
    }

    #[test]
    fn rejects_truncated_content_length_body() {
        let response = b"HTTP/1.1 200 OK\r\nContent-Length: 20\r\nConnection: close\r\n\r\nshort".to_vec();
        let port = serve(vec![response]);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap();
        let err = fetch_with(&url, Duration::from_secs(5), 3).unwrap_err();
        match err {
            NetError::BadResponse(msg) => assert!(msg.contains("truncated body"), "{msg}"),
            other => panic!("unexpected error: {other:?}"),
        }
    }

    #[test]
    fn chunked_transfer_encoding_ignores_content_length() {
        let response = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nContent-Length: 9999\r\n\r\n5\r\nhello\r\n0\r\n\r\n".to_vec();
        let port = serve(vec![response]);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap();
        let res = fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(res.body_text(), "hello");
    }

    #[test]
    fn rejects_redirect_to_unsupported_scheme() {
        let first = b"HTTP/1.1 302 Found\r\nLocation: ftp://example.com/file\r\nContent-Length: 0\r\n\r\n".to_vec();
        let port = serve(vec![first]);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap();
        let err = fetch_with(&url, Duration::from_secs(5), 3).unwrap_err();
        assert_eq!(err, NetError::UnsupportedScheme("ftp".to_string()));
        assert!(!err.to_string().contains("TLS not implemented"));
    }

    #[test]
    fn decodes_windows_1252_from_content_type_header() {
        let mut response =
            b"HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=windows-1252\r\nContent-Length: 8\r\nConnection: close\r\n\r\n".to_vec();
        response.extend_from_slice(b"<p>\x80</p>");
        let port = serve(vec![response]);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap();
        let res = fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        let (text, label) = res.decoded_body();
        assert_eq!(label, "windows-1252");
        assert_eq!(text, "<p>€</p>");
    }

    #[test]
    fn decodes_windows_1252_from_meta_charset() {
        let body = b"<html><head><meta charset=\"windows-1252\"></head><body><p>\x80</p></body></html>";
        let mut response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        )
        .into_bytes();
        response.extend_from_slice(body);
        let port = serve(vec![response]);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap();
        let res = fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        let (text, label) = res.decoded_body();
        assert_eq!(label, "windows-1252");
        assert!(text.contains('€'));
    }

    #[test]
    fn decodes_meta_http_equiv_charset() {
        let body = b"<html><head><meta http-equiv=\"Content-Type\" content=\"text/html; charset=windows-1252\"></head><body>\x80</body></html>";
        let (text, label) = decode_body(body, Some("text/html"));
        assert_eq!(label, "windows-1252");
        assert!(text.contains('€'));
    }

    #[test]
    fn decodes_utf16_bom_and_strips_bom() {
        let mut bytes = vec![0xFF, 0xFE];
        for unit in "hi".encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        let (text, label) = decode_body(&bytes, Some("text/plain"));
        assert_eq!(label, "UTF-16LE");
        assert_eq!(text, "hi");
    }

    #[test]
    fn falls_back_to_utf8() {
        let (text, label) = decode_body("héllo".as_bytes(), None);
        assert_eq!(label, "UTF-8");
        assert_eq!(text, "héllo");
    }

    #[test]
    fn fetch_cancellable_stops_when_flag_cleared() {
        let alive = AtomicBool::new(false);
        let url = Url::parse("http://127.0.0.1:1/").unwrap();
        let err = fetch_cancellable(&url, Duration::from_secs(5), &alive).unwrap_err();
        assert_eq!(err, NetError::Cancelled);
    }

    #[test]
    fn fetch_cancellable_aborts_during_body_read() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 1024];
                let _ = stream.read(&mut buf);
                // Keep the connection open without sending a response.
                thread::sleep(Duration::from_millis(800));
            }
        });
        let alive = Arc::new(AtomicBool::new(true));
        let flag = Arc::clone(&alive);
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(80));
            flag.store(false, Ordering::Relaxed);
        });
        let url = Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap();
        let start = Instant::now();
        let err = fetch_cancellable(&url, Duration::from_secs(5), &alive).unwrap_err();
        assert_eq!(err, NetError::Cancelled);
        assert!(start.elapsed() < Duration::from_secs(2));
    }

    // ---- cookie tests -----------------------------------------------------

    use std::sync::mpsc;

    static COOKIE_TEST_LOCK: Mutex<()> = Mutex::new(());

    struct CookieTestGuard {
        _guard: std::sync::MutexGuard<'static, ()>,
    }

    impl Drop for CookieTestGuard {
        fn drop(&mut self) {
            clear_cookies();
        }
    }

    fn cookie_test_guard() -> CookieTestGuard {
        let guard = COOKIE_TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        clear_cookies();
        CookieTestGuard { _guard: guard }
    }

    fn response_with_headers(
        status_line: &str,
        extra_headers: &[&str],
        body: &str,
    ) -> Vec<u8> {
        let mut response = format!(
            "HTTP/1.1 {status_line}\r\nContent-Length: {}\r\nConnection: close\r\n",
            body.len()
        );
        for header in extra_headers {
            response.push_str(header);
            response.push_str("\r\n");
        }
        response.push_str("\r\n");
        response.push_str(body);
        response.into_bytes()
    }

    fn serve_capturing(responses: Vec<Vec<u8>>) -> (u16, mpsc::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            for response in responses {
                let (mut stream, _) = listener.accept().unwrap();
                let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
                let mut request = Vec::new();
                let mut buf = [0u8; 1024];
                loop {
                    match stream.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            request.extend_from_slice(&buf[..n]);
                            if request.windows(4).any(|w| w == b"\r\n\r\n") {
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
                let _ = tx.send(String::from_utf8_lossy(&request).into_owned());
                stream.write_all(&response).unwrap();
                let _ = stream.flush();
            }
        });
        (port, rx)
    }

    #[test]
    fn cookie_stored_and_sent_on_next_fetch() {
        let _guard = cookie_test_guard();
        let responses = vec![
            response_with_headers(
                "200 OK",
                &["Set-Cookie: session=abc123; Path=/"],
                "first",
            ),
            response_with_headers("200 OK", &[], "second"),
        ];
        let (port, rx) = serve_capturing(responses);
        let base = format!("http://localhost:{port}");
        let first_url = Url::parse(&format!("{base}/set")).unwrap();
        fetch_with(&first_url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(cookie_count(), 1);
        let first_req = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(!first_req.contains("Cookie:"), "{first_req}");

        let second_url = Url::parse(&format!("{base}/next")).unwrap();
        let res = fetch_with(&second_url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(res.body_text(), "second");
        let second_req = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(
            second_req.contains("\r\nCookie: session=abc123\r\n"),
            "{second_req}"
        );
        assert_eq!(
            cookie_header_for(&Url::parse(&format!("{base}/anything")).unwrap()).as_deref(),
            Some("session=abc123")
        );
    }

    #[test]
    fn redirect_set_cookie_is_sent_to_target() {
        let _guard = cookie_test_guard();
        let responses = vec![
            response_with_headers(
                "302 Found",
                &["Location: /final", "Set-Cookie: ticket=xyz; Path=/"],
                "",
            ),
            response_with_headers("200 OK", &[], "final"),
        ];
        let (port, rx) = serve_capturing(responses);
        let url = Url::parse(&format!("http://localhost:{port}/start")).unwrap();
        let res = fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(res.status, 200);
        assert_eq!(res.body_text(), "final");
        let _first_req = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let second_req = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(second_req.starts_with("GET /final HTTP/1.1"), "{second_req}");
        assert!(
            second_req.contains("\r\nCookie: ticket=xyz\r\n"),
            "{second_req}"
        );
    }

    #[test]
    fn domain_mismatch_is_rejected() {
        let _guard = cookie_test_guard();
        let response = response_with_headers(
            "200 OK",
            &["Set-Cookie: evil=1; Domain=example.com; Path=/"],
            "ok",
        );
        let (port, _rx) = serve_capturing(vec![response]);
        let url = Url::parse(&format!("http://localhost:{port}/")).unwrap();
        fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(cookie_count(), 0);
        assert!(cookie_header_for(&url).is_none());
    }

    #[test]
    fn domain_matching_allows_subdomains() {
        let _guard = cookie_test_guard();
        store_set_cookie(
            &Url::parse("http://example.com/").unwrap(),
            "wide=1; Domain=.example.com; Path=/",
        );
        assert_eq!(
            cookie_header_for(&Url::parse("http://sub.example.com/x").unwrap()).as_deref(),
            Some("wide=1")
        );
        assert!(cookie_header_for(&Url::parse("http://notexample.com/").unwrap()).is_none());
        // Host-only cookie is not sent to subdomains.
        clear_cookies();
        store_set_cookie(
            &Url::parse("http://example.com/").unwrap(),
            "tight=1; Path=/",
        );
        assert_eq!(
            cookie_header_for(&Url::parse("http://example.com/x").unwrap()).as_deref(),
            Some("tight=1")
        );
        assert!(cookie_header_for(&Url::parse("http://sub.example.com/").unwrap()).is_none());
    }

    #[test]
    fn path_scoping_and_longest_path_first_ordering() {
        let _guard = cookie_test_guard();
        let response = response_with_headers(
            "200 OK",
            &[
                "Set-Cookie: root=1; Path=/",
                "Set-Cookie: app=2; Path=/app",
                "Set-Cookie: deep=3; Path=/app/sub",
            ],
            "ok",
        );
        let (port, _rx) = serve_capturing(vec![response]);
        let base = format!("http://localhost:{port}");
        fetch_with(
            &Url::parse(&format!("{base}/app/sub/page")).unwrap(),
            Duration::from_secs(5),
            3,
        )
        .unwrap();
        assert_eq!(cookie_count(), 3);
        assert_eq!(
            cookie_header_for(&Url::parse(&format!("{base}/app/sub/other")).unwrap()).as_deref(),
            Some("deep=3; app=2; root=1")
        );
        assert_eq!(
            cookie_header_for(&Url::parse(&format!("{base}/app/other")).unwrap()).as_deref(),
            Some("app=2; root=1")
        );
        // "/application" must not match cookie path "/app".
        assert_eq!(
            cookie_header_for(&Url::parse(&format!("{base}/application")).unwrap()).as_deref(),
            Some("root=1")
        );
        assert_eq!(
            cookie_header_for(&Url::parse(&format!("{base}/")).unwrap()).as_deref(),
            Some("root=1")
        );
    }

    #[test]
    fn default_path_is_request_directory() {
        let _guard = cookie_test_guard();
        let response = response_with_headers(
            "200 OK",
            &["Set-Cookie: def=1"],
            "ok",
        );
        let (port, _rx) = serve_capturing(vec![response]);
        let base = format!("http://localhost:{port}");
        fetch_with(
            &Url::parse(&format!("{base}/app/page")).unwrap(),
            Duration::from_secs(5),
            3,
        )
        .unwrap();
        assert_eq!(
            cookie_header_for(&Url::parse(&format!("{base}/app/other")).unwrap()).as_deref(),
            Some("def=1")
        );
        assert!(cookie_header_for(&Url::parse(&format!("{base}/other")).unwrap()).is_none());
    }

    #[test]
    fn max_age_zero_deletes_cookie() {
        let _guard = cookie_test_guard();
        let responses = vec![
            response_with_headers(
                "200 OK",
                &["Set-Cookie: temp=1; Path=/; Max-Age=3600"],
                "set",
            ),
            response_with_headers(
                "200 OK",
                &["Set-Cookie: temp=; Path=/; Max-Age=0"],
                "deleted",
            ),
            response_with_headers("200 OK", &[], "after"),
        ];
        let (port, rx) = serve_capturing(responses);
        let base = format!("http://localhost:{port}");
        let url = Url::parse(&format!("{base}/")).unwrap();
        fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(cookie_header_for(&url).as_deref(), Some("temp=1"));
        let _ = rx.recv_timeout(Duration::from_secs(2));
        fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(cookie_count(), 0);
        assert!(cookie_header_for(&url).is_none());
        let _ = rx.recv_timeout(Duration::from_secs(2));
        fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        let req = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(!req.contains("Cookie:"), "{req}");
    }

    #[test]
    fn secure_cookie_only_matches_https() {
        let _guard = cookie_test_guard();
        let response = response_with_headers(
            "200 OK",
            &["Set-Cookie: sec=1; Path=/; Secure; HttpOnly"],
            "ok",
        );
        let (port, _rx) = serve_capturing(vec![response]);
        let http_url = Url::parse(&format!("http://localhost:{port}/")).unwrap();
        fetch_with(&http_url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(cookie_count(), 1);
        assert!(cookie_header_for(&http_url).is_none());
        let https_url = Url::parse(&format!("https://localhost:{port}/")).unwrap();
        assert_eq!(cookie_header_for(&https_url).as_deref(), Some("sec=1"));
    }

    #[test]
    fn expired_cookie_not_sent() {
        let _guard = cookie_test_guard();
        let responses = vec![
            response_with_headers(
                "200 OK",
                &[
                    "Set-Cookie: stale=1; Expires=Thu, 01 Jan 1970 00:00:00 GMT; Path=/",
                    "Set-Cookie: future=2; Expires=Wed, 21 Oct 2037 07:28:00 GMT; Path=/",
                ],
                "set",
            ),
            response_with_headers("200 OK", &[], "next"),
        ];
        let (port, rx) = serve_capturing(responses);
        let base = format!("http://localhost:{port}");
        let url = Url::parse(&format!("{base}/")).unwrap();
        fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(cookie_count(), 1);
        assert_eq!(cookie_header_for(&url).as_deref(), Some("future=2"));
        let _ = rx.recv_timeout(Duration::from_secs(2));

        // Directly inject an already-expired entry (simulating clock advance).
        {
            let mut jar = lock_jar();
            let seq = jar.next_seq;
            jar.next_seq += 1;
            jar.cookies.push(StoredCookie {
                name: "gone".to_string(),
                value: "1".to_string(),
                domain: "localhost".to_string(),
                host_only: true,
                path: "/".to_string(),
                secure: false,
                http_only: false,
                same_site: None,
                expires_at: Some(now_unix().saturating_sub(1)),
                created_seq: seq,
            });
        }
        assert_eq!(cookie_count(), 1);
        let res = fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(res.body_text(), "next");
        let req = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(req.contains("\r\nCookie: future=2\r\n"), "{req}");
        assert!(!req.contains("gone"), "{req}");
        assert!(!req.contains("stale"), "{req}");
    }

    #[test]
    fn set_cookie_from_error_status_is_stored() {
        let _guard = cookie_test_guard();
        let response = response_with_headers(
            "404 Not Found",
            &["Set-Cookie: err=1; Path=/"],
            "missing",
        );
        let (port, _rx) = serve_capturing(vec![response]);
        let url = Url::parse(&format!("http://localhost:{port}/")).unwrap();
        let res = fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(res.status, 404);
        assert_eq!(cookie_header_for(&url).as_deref(), Some("err=1"));
    }

    #[test]
    fn export_import_cookies_roundtrip() {
        let _guard = cookie_test_guard();
        let response = response_with_headers(
            "200 OK",
            &[
                "Set-Cookie: a=1; Path=/; Max-Age=3600",
                "Set-Cookie: b=2; Path=/app; Max-Age=3600; Secure",
            ],
            "ok",
        );
        let (port, _rx) = serve_capturing(vec![response]);
        let base = format!("http://localhost:{port}");
        fetch_with(
            &Url::parse(&format!("{base}/")).unwrap(),
            Duration::from_secs(5),
            3,
        )
        .unwrap();
        let exported = export_cookies();
        assert_eq!(exported.len(), 2);
        assert!(exported.iter().any(|l| l.contains("Domain=localhost")));
        assert!(exported.iter().any(|l| l.contains("HostOnly")));
        assert!(exported.iter().any(|l| l.contains("Expires=")));
        assert!(exported.iter().any(|l| l.contains("Secure")));

        clear_cookies();
        assert_eq!(cookie_count(), 0);
        assert!(export_cookies().is_empty());
        import_cookies(&exported);
        assert_eq!(cookie_count(), 2);
        assert_eq!(
            cookie_header_for(&Url::parse(&format!("{base}/app/x")).unwrap()).as_deref(),
            Some("a=1") // b is Secure, so not sent over http
        );
        assert_eq!(
            cookie_header_for(&Url::parse(&format!("https://localhost:{port}/app/x")).unwrap())
                .as_deref(),
            Some("b=2; a=1")
        );
    }

    #[test]
    fn samesite_attributes_persist_across_export_import() {
        let _guard = cookie_test_guard();
        store_set_cookie(
            &Url::parse("http://example.com/").unwrap(),
            "s=1; Domain=example.com; Path=/; SameSite=Strict; Max-Age=3600",
        );
        store_set_cookie(
            &Url::parse("http://example.com/").unwrap(),
            "l=1; Domain=example.com; Path=/; SameSite=Lax; Max-Age=3600",
        );
        store_set_cookie(
            &Url::parse("http://example.com/").unwrap(),
            "n=1; Domain=example.com; Path=/; SameSite=None; Max-Age=3600",
        );
        let exported = export_cookies();
        assert!(exported.iter().any(|l| l.contains("SameSite=Strict")), "{exported:?}");
        assert!(exported.iter().any(|l| l.contains("SameSite=Lax")), "{exported:?}");
        assert!(exported.iter().any(|l| l.contains("SameSite=None")), "{exported:?}");
        clear_cookies();
        import_cookies(&exported);
        let header = cookie_header_for(&Url::parse("http://example.com/").unwrap()).unwrap();
        assert!(header.contains("s=1") && header.contains("l=1") && header.contains("n=1"), "{header}");
    }

    #[test]
    fn export_skips_session_cookies_but_keeps_persistent() {
        let _guard = cookie_test_guard();
        let url = Url::parse("http://example.com/").unwrap();
        store_set_cookie(&url, "session=1; Path=/");
        store_set_cookie(&url, "persist=2; Path=/; Max-Age=3600");

        let exported = export_cookies();
        assert_eq!(exported.len(), 1, "{exported:?}");
        assert!(exported[0].starts_with("persist=2;"), "{exported:?}");
        assert!(exported[0].contains("Expires="), "{exported:?}");
        assert!(!exported.iter().any(|l| l.contains("session=1")), "{exported:?}");
        // The session cookie still lives in memory for this session.
        let header = cookie_header_for(&url).unwrap();
        assert!(header.contains("session=1") && header.contains("persist=2"), "{header}");

        // Old exported lines without Expires still import as memory-only session cookies.
        clear_cookies();
        import_cookies(&["legacy=3; Domain=example.com; HostOnly; Path=/".to_string()]);
        let header = cookie_header_for(&url).unwrap();
        assert!(header.contains("legacy=3"), "{header}");
        assert!(export_cookies().is_empty());
    }

    #[test]
    fn cookie_policy_omit_sends_no_cookie_header() {
        let _guard = cookie_test_guard();
        store_set_cookie(
            &Url::parse("http://127.0.0.1/").unwrap(),
            "jar=1; Path=/",
        );
        let response = raw_response("200 OK", &[], b"ok");
        let (port, rx) = serve_capturing_full(vec![response]);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/page")).unwrap();
        assert_eq!(cookie_header_for(&url).as_deref(), Some("jar=1"));
        let req = HttpRequest::new(url, "GET")
            .header("Cookie", "caller=1")
            .cookie_policy(CookiePolicy::Omit)
            .timeout(Duration::from_secs(5));
        let res = fetch_request(&req, None).unwrap();
        assert_eq!(res.body_text(), "ok");
        let raw = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let text = String::from_utf8_lossy(&raw);
        assert!(!text.to_ascii_lowercase().contains("\r\ncookie:"), "{text}");
    }

    #[test]
    fn samesite_policy_filters_by_site_and_navigation_context() {
        let _guard = cookie_test_guard();
        for domain in ["example.com", "other.test"] {
            let origin = Url::parse(&format!("http://{domain}/")).unwrap();
            store_set_cookie(
                &origin,
                &format!("strict=1; Domain={domain}; Path=/; SameSite=Strict"),
            );
            store_set_cookie(
                &origin,
                &format!("lax=1; Domain={domain}; Path=/; SameSite=Lax"),
            );
            store_set_cookie(
                &origin,
                &format!("none=1; Domain={domain}; Path=/; SameSite=None"),
            );
            store_set_cookie(&origin, &format!("unspec=1; Domain={domain}; Path=/"));
        }

        let initiator = site_key(&Url::parse("http://www.example.com/page").unwrap());
        assert_eq!(initiator, "http://example.com");
        let same_site_target = Url::parse("http://example.com/app").unwrap();
        let cross_site_target = Url::parse("http://other.test/app").unwrap();

        let same_site_policy = CookiePolicy::SameSite {
            site_key: initiator.clone(),
            top_level: false,
            safe_method: true,
        };
        let same = cookie_header_for_policy(&same_site_target, &same_site_policy).unwrap();
        for name in ["strict=1", "lax=1", "none=1", "unspec=1"] {
            assert!(same.contains(name), "same-site missing {name}: {same}");
        }

        // Cross-site subresource: Strict and Lax are withheld; None and
        // unspecified are still sent.
        let cross = cookie_header_for_policy(&cross_site_target, &same_site_policy).unwrap();
        assert!(!cross.contains("strict=1"), "{cross}");
        assert!(!cross.contains("lax=1"), "{cross}");
        assert!(cross.contains("none=1"), "{cross}");
        assert!(cross.contains("unspec=1"), "{cross}");

        // Cross-site top-level safe navigation sends Lax but not Strict.
        let nav_policy = CookiePolicy::SameSite {
            site_key: initiator.clone(),
            top_level: true,
            safe_method: true,
        };
        let nav = cookie_header_for_policy(&cross_site_target, &nav_policy).unwrap();
        assert!(!nav.contains("strict=1"), "{nav}");
        assert!(nav.contains("lax=1"), "{nav}");
        assert!(nav.contains("none=1"), "{nav}");
        assert!(nav.contains("unspec=1"), "{nav}");

        // Cross-site unsafe top-level request withholds Lax too.
        let unsafe_nav_policy = CookiePolicy::SameSite {
            site_key: initiator.clone(),
            top_level: true,
            safe_method: false,
        };
        let unsafe_nav =
            cookie_header_for_policy(&cross_site_target, &unsafe_nav_policy).unwrap();
        assert!(!unsafe_nav.contains("strict=1"), "{unsafe_nav}");
        assert!(!unsafe_nav.contains("lax=1"), "{unsafe_nav}");
        assert!(unsafe_nav.contains("none=1"), "{unsafe_nav}");

        // Unrestricted default keeps sending all explicit SameSite cookies.
        let unrestricted =
            cookie_header_for_policy(&same_site_target, &CookiePolicy::Unrestricted).unwrap();
        assert!(unrestricted.contains("strict=1"), "{unrestricted}");
        assert!(unrestricted.contains("lax=1"), "{unrestricted}");
    }

    #[test]
    fn site_key_approximates_registrable_site() {
        assert_eq!(
            site_key(&Url::parse("https://sub.example.com/a").unwrap()),
            "https://example.com"
        );
        assert_eq!(
            site_key(&Url::parse("https://a.b.example.com/").unwrap()),
            "https://example.com"
        );
        assert_eq!(
            site_key(&Url::parse("http://example.com/").unwrap()),
            "http://example.com"
        );
        assert_eq!(
            site_key(&Url::parse("http://localhost:1234/").unwrap()),
            "http://localhost"
        );
        assert_eq!(
            site_key(&Url::parse("http://127.0.0.1:9999/").unwrap()),
            "http://127.0.0.1"
        );
        assert_eq!(
            site_key(&Url::parse("http://[::1]:9999/").unwrap()),
            "http://[::1]"
        );
        // Scheme is part of the key.
        assert_ne!(
            site_key(&Url::parse("http://example.com/").unwrap()),
            site_key(&Url::parse("https://example.com/").unwrap())
        );
    }

    #[test]
    fn redirect_rechecks_cookie_policy_per_hop() {
        let _guard = cookie_test_guard();
        let target = serve_capturing_full(vec![raw_response("200 OK", &[], b"final")]);
        let (port2, rx2) = target;
        let location = format!("http://127.0.0.1:{port2}/final");
        let first = serve_capturing_full(vec![raw_response(
            "302 Found",
            &[&format!("Location: {location}")],
            b"",
        )]);
        let (port1, rx1) = first;
        let start = Url::parse(&format!("http://127.0.0.1:{port1}/start")).unwrap();
        store_set_cookie(&Url::parse("http://127.0.0.1/").unwrap(), "hop=1; Path=/");

        let origin_start = format!("http://127.0.0.1:{port1}");
        let policy = CookiePolicy::SameOrigin { origin: origin_start };
        let req = HttpRequest::new(start, "GET")
            .cookie_policy(policy)
            .timeout(Duration::from_secs(5));
        let res = fetch_request(&req, None).unwrap();
        assert_eq!(res.body_text(), "final");
        let first_req = String::from_utf8_lossy(&rx1.recv_timeout(Duration::from_secs(2)).unwrap())
            .into_owned();
        let second_req = String::from_utf8_lossy(&rx2.recv_timeout(Duration::from_secs(2)).unwrap())
            .into_owned();
        assert!(first_req.contains("\r\nCookie: hop=1\r\n"), "{first_req}");
        assert!(!second_req.to_ascii_lowercase().contains("\r\ncookie:"), "{second_req}");
    }

    #[test]
    fn samesite_still_sent_on_same_site_redirect_without_origin_lock() {
        let _guard = cookie_test_guard();
        let target = serve_capturing_full(vec![raw_response("200 OK", &[], b"final")]);
        let (port2, rx2) = target;
        let location = format!("http://127.0.0.1:{port2}/final");
        let first = serve_capturing_full(vec![raw_response(
            "302 Found",
            &[&format!("Location: {location}")],
            b"",
        )]);
        let (port1, rx1) = first;
        let start = Url::parse(&format!("http://127.0.0.1:{port1}/start")).unwrap();
        store_set_cookie(&Url::parse("http://127.0.0.1/").unwrap(), "hop=1; Path=/; SameSite=Strict");
        let policy = CookiePolicy::SameSite {
            site_key: site_key(&start),
            top_level: false,
            safe_method: true,
        };
        let req = HttpRequest::new(start, "GET")
            .cookie_policy(policy)
            .timeout(Duration::from_secs(5));
        fetch_request(&req, None).unwrap();
        let first_req = String::from_utf8_lossy(&rx1.recv_timeout(Duration::from_secs(2)).unwrap())
            .into_owned();
        let second_req = String::from_utf8_lossy(&rx2.recv_timeout(Duration::from_secs(2)).unwrap())
            .into_owned();
        // Same site_key (scheme+host ignores port), so Strict is sent on both.
        assert!(first_req.contains("\r\nCookie: hop=1\r\n"), "{first_req}");
        assert!(second_req.contains("\r\nCookie: hop=1\r\n"), "{second_req}");
    }

    #[test]
    fn cookie_jar_caps_at_500_evicting_oldest() {
        let _guard = cookie_test_guard();
        let lines: Vec<String> = (0..510)
            .map(|i| format!("c{i}=v; Domain=cap.test; HostOnly; Path=/"))
            .collect();
        import_cookies(&lines);
        assert_eq!(cookie_count(), 500);
        let header = cookie_header_for(&Url::parse("http://cap.test/").unwrap()).unwrap();
        assert!(header.starts_with("c10=v; "), "unexpected start: {}", &header[..20.min(header.len())]);
        assert!(!header.contains("c9=v"));
        assert!(header.contains("c509=v"));
    }

    #[test]
    fn parses_http_cookie_dates() {
        let rfc1123 = parse_http_date("Wed, 21 Oct 2015 07:28:00 GMT").unwrap();
        let rfc850 = parse_http_date("Wednesday, 21-Oct-15 07:28:00 GMT").unwrap();
        let asctime = parse_http_date("Wed Oct 21 07:28:00 2015").unwrap();
        assert_eq!(rfc1123, 1445412480);
        assert_eq!(rfc850, rfc1123);
        assert_eq!(asctime, rfc1123);
        assert!(parse_http_date("not a real date").is_none());
    }

    // ---- content-encoding / request / cookie additions --------------------

    fn gzip_bytes(data: &[u8]) -> Vec<u8> {
        use flate2::read::GzEncoder;
        use flate2::Compression;
        let mut out = Vec::new();
        GzEncoder::new(data, Compression::default())
            .read_to_end(&mut out)
            .unwrap();
        out
    }

    fn zlib_bytes(data: &[u8]) -> Vec<u8> {
        use flate2::read::ZlibEncoder;
        use flate2::Compression;
        let mut out = Vec::new();
        ZlibEncoder::new(data, Compression::default())
            .read_to_end(&mut out)
            .unwrap();
        out
    }

    fn raw_deflate_bytes(data: &[u8]) -> Vec<u8> {
        use flate2::read::DeflateEncoder;
        use flate2::Compression;
        let mut out = Vec::new();
        DeflateEncoder::new(data, Compression::default())
            .read_to_end(&mut out)
            .unwrap();
        out
    }

    fn brotli_bytes(data: &[u8]) -> Vec<u8> {
        let mut reader = brotli::CompressorReader::new(Cursor::new(data), 4096, 5, 22);
        let mut out = Vec::new();
        reader.read_to_end(&mut out).unwrap();
        out
    }

    fn raw_response(status: &str, headers: &[&str], body: &[u8]) -> Vec<u8> {
        let mut out = format!("HTTP/1.1 {status}\r\n");
        for header in headers {
            out.push_str(header);
            out.push_str("\r\n");
        }
        out.push_str(&format!("Content-Length: {}\r\nConnection: close\r\n\r\n", body.len()));
        let mut bytes = out.into_bytes();
        bytes.extend_from_slice(body);
        bytes
    }

    fn serve_capturing_full(responses: Vec<Vec<u8>>) -> (u16, mpsc::Receiver<Vec<u8>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            for response in responses {
                let (mut stream, _) = listener.accept().unwrap();
                let _ = stream.set_read_timeout(Some(Duration::from_millis(1000)));
                let mut request = Vec::new();
                let mut buf = [0u8; 4096];
                let mut header_end = None;
                let mut content_length = 0usize;
                loop {
                    match stream.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            request.extend_from_slice(&buf[..n]);
                            if header_end.is_none() {
                                if let Some(pos) = find_bytes(&request, b"\r\n\r\n") {
                                    header_end = Some(pos + 4);
                                    let head = String::from_utf8_lossy(&request[..pos])
                                        .to_ascii_lowercase();
                                    for line in head.split("\r\n") {
                                        if let Some(v) = line.strip_prefix("content-length:") {
                                            content_length = v.trim().parse().unwrap_or(0);
                                        }
                                    }
                                }
                            }
                            if let Some(end) = header_end {
                                if request.len() >= end + content_length {
                                    break;
                                }
                            }
                        }
                        Err(_) => break,
                    }
                }
                let _ = tx.send(request);
                stream.write_all(&response).unwrap();
                let _ = stream.flush();
            }
        });
        (port, rx)
    }

    #[test]
    fn decompresses_gzip_and_updates_headers() {
        let plain = b"<html>compressed hello</html>";
        let gz = gzip_bytes(plain);
        let response = raw_response(
            "200 OK",
            &["Content-Type: text/html", "Content-Encoding: gzip"],
            &gz,
        );
        let (port, rx) = serve_capturing_full(vec![response]);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap();
        let res = fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(res.body, plain);
        assert_eq!(res.body_text(), String::from_utf8_lossy(plain));
        assert_eq!(res.header("content-encoding"), None);
        assert_eq!(
            res.header("content-length"),
            Some(plain.len().to_string().as_str())
        );
        assert_eq!(res.header("x-original-content-encoding"), Some("gzip"));
        assert_eq!(
            res.header("x-original-content-length"),
            Some(gz.len().to_string().as_str())
        );
        let (text, label) = res.decoded_body();
        assert_eq!(label, "UTF-8");
        assert_eq!(text, String::from_utf8_lossy(plain));
        let req = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let req = String::from_utf8_lossy(&req);
        assert!(req.contains("Accept-Encoding: gzip, deflate, br\r\n"), "{req}");
    }

    #[test]
    fn decompresses_deflate_zlib_and_raw() {
        let plain = b"deflate payload";
        let zlib = zlib_bytes(plain);
        let raw = raw_deflate_bytes(plain);
        let responses = vec![
            raw_response("200 OK", &["Content-Encoding: deflate"], &zlib),
            raw_response("200 OK", &["Content-Encoding: deflate"], &raw),
        ];
        let (port, _rx) = serve_capturing_full(responses);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap();
        assert_eq!(
            fetch_with(&url, Duration::from_secs(5), 3).unwrap().body,
            plain
        );
        assert_eq!(
            fetch_with(&url, Duration::from_secs(5), 3).unwrap().body,
            plain
        );
    }

    #[test]
    fn decompresses_brotli() {
        let plain = b"brotli payload with \xC3\xBCnicode";
        let br = brotli_bytes(plain);
        let response = raw_response("200 OK", &["Content-Encoding: br"], &br);
        let (port, _rx) = serve_capturing_full(vec![response]);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap();
        let res = fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(res.body, plain);
        assert_eq!(res.header("content-encoding"), None);
        assert_eq!(res.header("x-original-content-encoding"), Some("br"));
    }

    #[test]
    fn decompresses_chunked_gzip() {
        let plain = b"chunked and gzipped body";
        let gz = gzip_bytes(plain);
        let mut body = Vec::new();
        for chunk in gz.chunks(7) {
            body.extend_from_slice(format!("{:x}\r\n", chunk.len()).as_bytes());
            body.extend_from_slice(chunk);
            body.extend_from_slice(b"\r\n");
        }
        body.extend_from_slice(b"0\r\n\r\n");
        let mut response = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nContent-Encoding: gzip\r\n\r\n".to_vec();
        response.extend_from_slice(&body);
        let (port, _rx) = serve_capturing_full(vec![response]);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap();
        let res = fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(res.body, plain);
        assert_eq!(res.header("transfer-encoding"), None);
        assert_eq!(res.header("content-encoding"), None);
        assert_eq!(
            res.header("content-length"),
            Some(plain.len().to_string().as_str())
        );
    }

    #[test]
    fn decodes_chained_content_encodings_in_reverse() {
        let plain = b"chained encoding body";
        let gz = gzip_bytes(plain);
        let br = brotli_bytes(&gz);
        let response = raw_response("200 OK", &["Content-Encoding: gzip, br"], &br);
        let (port, _rx) = serve_capturing_full(vec![response]);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap();
        let res = fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(res.body, plain);
        assert_eq!(res.header("x-original-content-encoding"), Some("gzip, br"));
    }

    #[test]
    fn invalid_gzip_returns_bad_response() {
        let response = raw_response("200 OK", &["Content-Encoding: gzip"], b"not gzip");
        let (port, _rx) = serve_capturing_full(vec![response]);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap();
        let err = fetch_with(&url, Duration::from_secs(5), 3).unwrap_err();
        match err {
            NetError::BadResponse(msg) => {
                assert!(msg.contains("gzip"), "{msg}");
            }
            other => panic!("unexpected error: {other:?}"),
        }
    }

    #[test]
    fn unsupported_content_encoding_is_rejected() {
        let response = raw_response("200 OK", &["Content-Encoding: zstd"], b"whatever");
        let (port, _rx) = serve_capturing_full(vec![response]);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap();
        let err = fetch_with(&url, Duration::from_secs(5), 3).unwrap_err();
        assert!(matches!(err, NetError::BadResponse(ref m) if m.contains("zstd")), "{err:?}");
    }

    #[test]
    fn rejects_decompressed_body_over_limit() {
        let big = vec![b'a'; MAX_DECOMPRESSED_SIZE + 1024];
        let gz = gzip_bytes(&big);
        assert!(gz.len() < MAX_RESPONSE_SIZE);
        let response = raw_response("200 OK", &["Content-Encoding: gzip"], &gz);
        let (port, _rx) = serve_capturing_full(vec![response]);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap();
        let err = fetch_with(&url, Duration::from_secs(10), 3).unwrap_err();
        match err {
            NetError::BadResponse(msg) => assert!(msg.contains("too large"), "{msg}"),
            other => panic!("unexpected error: {other:?}"),
        }
    }

    #[test]
    fn posts_body_and_caller_headers() {
        let _guard = cookie_test_guard();
        let response = raw_response(
            "201 Created",
            &["Content-Type: application/json", "X-Reply: yes"],
            b"{\"ok\":true}",
        );
        let (port, rx) = serve_capturing_full(vec![response]);
        // Pre-seed a jar cookie to verify defaults merge with caller headers.
        store_set_cookie(
            &Url::parse("http://127.0.0.1/").unwrap(),
            "jar=1; Path=/",
        );
        let url = Url::parse(&format!("http://127.0.0.1:{port}/api/items?x=1")).unwrap();
        let req = HttpRequest::new(url.clone(), "POST")
            .header("Content-Type", "application/json")
            .header("X-Custom", "abc")
            .header("User-Agent", "Custom/1.0")
            .body(b"{\"name\":\"foren\"}".to_vec())
            .timeout(Duration::from_secs(5));
        let res = fetch_request(&req, None).unwrap();
        assert_eq!(res.status, 201);
        assert_eq!(res.reason, "Created");
        assert_eq!(res.header("x-reply"), Some("yes"));
        assert_eq!(res.body_text(), "{\"ok\":true}");
        let raw = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let req_text = String::from_utf8_lossy(&raw);
        assert!(req_text.starts_with("POST /api/items?x=1 HTTP/1.1\r\n"), "{req_text}");
        assert!(req_text.contains("\r\nContent-Type: application/json\r\n"), "{req_text}");
        assert!(req_text.contains("\r\nX-Custom: abc\r\n"), "{req_text}");
        assert!(req_text.contains("\r\nUser-Agent: Custom/1.0\r\n"), "{req_text}");
        assert!(req_text.contains("\r\nCookie: jar=1\r\n"), "{req_text}");
        assert!(
            req_text.contains(&format!(
                "\r\nContent-Length: {}\r\n",
                b"{\"name\":\"foren\"}".len()
            )),
            "{req_text}"
        );
        assert!(raw.ends_with(b"{\"name\":\"foren\"}"));
    }

    #[test]
    fn supports_put_patch_delete_and_head() {
        let _guard = cookie_test_guard();
        let responses = vec![
            raw_response("200 OK", &["X-Method: put"], b"put-ok"),
            raw_response("200 OK", &["X-Method: patch"], b"patch-ok"),
            raw_response("204 No Content", &[], b""),
            // HEAD: Content-Length describes the would-be GET body, no body sent.
            b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\nContent-Type: text/plain\r\n\r\n".to_vec(),
        ];
        let (port, rx) = serve_capturing_full(responses);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/thing")).unwrap();

        let res = fetch_with_options(
            &url,
            "PUT",
            &[("Content-Type", "text/plain")],
            b"put-body",
            Duration::from_secs(5),
            None,
        )
        .unwrap();
        assert_eq!(res.body_text(), "put-ok");
        let req = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let req = String::from_utf8_lossy(&req);
        assert!(req.starts_with("PUT /thing HTTP/1.1\r\n"), "{req}");
        assert!(req.contains("\r\nContent-Type: text/plain\r\n"), "{req}");
        assert!(req.ends_with("\r\n\r\nput-body"), "{req}");

        let req_patch = HttpRequest::new(url.clone(), "patch")
            .header("Content-Type", "application/x-www-form-urlencoded")
            .body(b"a=1".to_vec())
            .timeout(Duration::from_secs(5));
        let res = fetch_request(&req_patch, None).unwrap();
        assert_eq!(res.body_text(), "patch-ok");
        let raw = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let text = String::from_utf8_lossy(&raw);
        assert!(text.starts_with("PATCH /thing HTTP/1.1\r\n"), "{text}");
        assert!(text.ends_with("\r\n\r\na=1"), "{text}");

        let req_delete = HttpRequest::new(url.clone(), "DELETE").timeout(Duration::from_secs(5));
        let res = fetch_request(&req_delete, None).unwrap();
        assert_eq!(res.status, 204);
        assert!(res.body.is_empty());
        let raw = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let text = String::from_utf8_lossy(&raw);
        assert!(text.starts_with("DELETE /thing HTTP/1.1\r\n"), "{text}");
        assert!(!text.to_ascii_lowercase().contains("content-length:"), "{text}");

        let req_head = HttpRequest::new(url.clone(), "HEAD").timeout(Duration::from_secs(5));
        let res = fetch_request(&req_head, None).unwrap();
        assert_eq!(res.status, 200);
        assert!(res.body.is_empty());
        assert_eq!(res.header("content-length"), Some("100"));
        let raw = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let text = String::from_utf8_lossy(&raw);
        assert!(text.starts_with("HEAD /thing HTTP/1.1\r\n"), "{text}");
    }

    #[test]
    fn redirect_302_post_becomes_get_without_body() {
        let _guard = cookie_test_guard();
        let responses = vec![
            b"HTTP/1.1 302 Found\r\nLocation: /done\r\nContent-Length: 0\r\n\r\n".to_vec(),
            raw_response("200 OK", &[], b"done"),
        ];
        let (port, rx) = serve_capturing_full(responses);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/submit")).unwrap();
        let req = HttpRequest::new(url, "POST")
            .header("Content-Type", "text/plain")
            .body(b"payload".to_vec())
            .timeout(Duration::from_secs(5));
        let res = fetch_request(&req, None).unwrap();
        assert_eq!(res.body_text(), "done");
        let first = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let first = String::from_utf8_lossy(&first);
        assert!(first.starts_with("POST /submit HTTP/1.1\r\n"), "{first}");
        assert!(first.ends_with("\r\n\r\npayload"), "{first}");
        let second = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let second = String::from_utf8_lossy(&second);
        assert!(second.starts_with("GET /done HTTP/1.1\r\n"), "{second}");
        assert!(!second.to_ascii_lowercase().contains("content-type:"), "{second}");
        assert!(!second.to_ascii_lowercase().contains("content-length:"), "{second}");
        assert!(!second.ends_with("payload"), "{second}");
    }

    #[test]
    fn redirect_303_turns_put_into_get_but_keeps_head() {
        let _guard = cookie_test_guard();
        let responses = vec![
            b"HTTP/1.1 303 See Other\r\nLocation: /result\r\nContent-Length: 0\r\n\r\n".to_vec(),
            raw_response("200 OK", &[], b"result"),
            b"HTTP/1.1 303 See Other\r\nLocation: /result2\r\nContent-Length: 0\r\n\r\n".to_vec(),
            b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\n".to_vec(),
        ];
        let (port, rx) = serve_capturing_full(responses);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/put")).unwrap();
        let req = HttpRequest::new(url.clone(), "PUT")
            .header("Content-Type", "text/plain")
            .body(b"data".to_vec())
            .timeout(Duration::from_secs(5));
        assert_eq!(fetch_request(&req, None).unwrap().body_text(), "result");
        let _first = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let second = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(String::from_utf8_lossy(&second).starts_with("GET /result HTTP/1.1\r\n"));

        let head = HttpRequest::new(url, "HEAD").timeout(Duration::from_secs(5));
        assert_eq!(fetch_request(&head, None).unwrap().status, 200);
        let _first = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let second = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(String::from_utf8_lossy(&second).starts_with("HEAD /result2 HTTP/1.1\r\n"));
    }

    #[test]
    fn redirect_307_and_308_preserve_method_and_body() {
        let _guard = cookie_test_guard();
        let responses = vec![
            b"HTTP/1.1 307 Temporary Redirect\r\nLocation: /v2\r\nContent-Length: 0\r\n\r\n".to_vec(),
            raw_response("200 OK", &[], b"v2"),
            b"HTTP/1.1 308 Permanent Redirect\r\nLocation: /v3\r\nContent-Length: 0\r\n\r\n".to_vec(),
            raw_response("200 OK", &[], b"v3"),
        ];
        let (port, rx) = serve_capturing_full(responses);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/v1")).unwrap();
        for (status_expected, body_expected) in [("307", "v2"), ("308", "v3")] {
            let req = HttpRequest::new(url.clone(), "POST")
                .header("Content-Type", "text/plain")
                .body(b"keep-me".to_vec())
                .timeout(Duration::from_secs(5));
            let res = fetch_request(&req, None).unwrap();
            assert_eq!(res.body_text(), body_expected);
            let _first = rx.recv_timeout(Duration::from_secs(2)).unwrap();
            let second = rx.recv_timeout(Duration::from_secs(2)).unwrap();
            let second = String::from_utf8_lossy(&second);
            assert!(
                second.starts_with(&format!(
                    "POST /{} HTTP/1.1\r\n",
                    if status_expected == "307" { "v2" } else { "v3" }
                )),
                "{second}"
            );
            assert!(second.contains("\r\nContent-Type: text/plain\r\n"), "{second}");
            assert!(second.ends_with("\r\n\r\nkeep-me"), "{second}");
        }
    }

    #[test]
    fn rejects_request_body_over_limit() {
        let url = Url::parse("http://127.0.0.1:1/").unwrap();
        let req = HttpRequest::new(url, "POST")
            .body(vec![b'x'; MAX_REQUEST_BODY + 1])
            .timeout(Duration::from_secs(1));
        let err = fetch_request(&req, None).unwrap_err();
        assert!(matches!(err, NetError::InvalidUrl(ref m) if m.contains("too large")), "{err:?}");
    }

    #[test]
    fn rejects_invalid_method_and_header_injection() {
        let url = Url::parse("http://127.0.0.1:1/").unwrap();
        let err = fetch_request(&HttpRequest::new(url.clone(), "GE T"), None).unwrap_err();
        assert!(matches!(err, NetError::InvalidUrl(_)));
        let err = fetch_request(
            &HttpRequest::new(url.clone(), "GET").header("X-Bad", "a\r\nInjected: 1"),
            None,
        )
        .unwrap_err();
        assert!(matches!(err, NetError::InvalidUrl(_)));
        let err = fetch_request(
            &HttpRequest::new(url, "GET").header("Bad Name", "x"),
            None,
        )
        .unwrap_err();
        assert!(matches!(err, NetError::InvalidUrl(_)));
    }

    #[test]
    fn skips_interim_1xx_response() {
        let response = b"HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 102 Processing\r\nX-Interim: 1\r\n\r\nHTTP/1.1 200 OK\r\nContent-Length: 5\r\nX-Final: yes\r\n\r\nhello".to_vec();
        let (port, _rx) = serve_capturing_full(vec![response]);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap();
        let res = fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(res.status, 200);
        assert_eq!(res.body_text(), "hello");
        assert_eq!(res.header("x-final"), Some("yes"));
        assert_eq!(res.header("x-interim"), None);
    }

    #[test]
    fn handles_http_10_response_and_empty_204_304() {
        let responses = vec![
            b"HTTP/1.0 200 OK\r\nContent-Type: text/plain\r\n\r\nold school".to_vec(),
            b"HTTP/1.1 304 Not Modified\r\nContent-Length: 999\r\nETag: \"x\"\r\n\r\n".to_vec(),
        ];
        let (port, _rx) = serve_capturing_full(responses);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap();
        let res = fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(res.status, 200);
        assert_eq!(res.reason, "OK");
        assert_eq!(res.body_text(), "old school");
        let res = fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(res.status, 304);
        assert!(res.body.is_empty());
        assert_eq!(res.header("etag"), Some("\"x\""));
    }

    #[test]
    fn cancel_flag_aborts_custom_request() {
        let alive = AtomicBool::new(false);
        let url = Url::parse("http://127.0.0.1:1/").unwrap();
        let req = HttpRequest::new(url, "POST").timeout(Duration::from_secs(5));
        let err = fetch_request(&req, Some(&alive)).unwrap_err();
        assert_eq!(err, NetError::Cancelled);
    }

    // ---- additional RFC 6265 cookie tests ---------------------------------

    #[test]
    fn httponly_and_samesite_roundtrip_export_import() {
        let _guard = cookie_test_guard();
        store_set_cookie(
            &Url::parse("http://example.com/").unwrap(),
            "s=1; Path=/; HttpOnly; SameSite=Lax; Max-Age=3600",
        );
        store_set_cookie(
            &Url::parse("http://example.com/").unwrap(),
            "t=2; Path=/; SameSite=Strict; Max-Age=3600",
        );
        store_set_cookie(
            &Url::parse("http://example.com/").unwrap(),
            "u=3; Path=/; SameSite=None; Secure; Max-Age=3600",
        );
        let exported = export_cookies();
        assert!(exported.iter().any(|l| l.contains("HttpOnly") && l.contains("SameSite=Lax")));
        assert!(exported.iter().any(|l| l.contains("SameSite=Strict")));
        assert!(exported.iter().any(|l| l.contains("SameSite=None") && l.contains("Secure")));
        clear_cookies();
        import_cookies(&exported);
        let exported_again = export_cookies();
        assert_eq!(exported.len(), exported_again.len());
        for line in &exported {
            assert!(exported_again.contains(line), "missing {line} in {exported_again:?}");
        }
    }

    #[test]
    fn ip_hosts_only_accept_exact_host_only_cookies() {
        let _guard = cookie_test_guard();
        let url = Url::parse("http://127.0.0.1/").unwrap();
        store_set_cookie(&url, "plain=1; Path=/");
        store_set_cookie(&url, "exact=2; Domain=127.0.0.1; Path=/");
        store_set_cookie(&url, "foreign=3; Domain=0.0.1; Path=/");
        store_set_cookie(&url, "wide=4; Domain=.1; Path=/");
        assert_eq!(cookie_count(), 2);
        assert_eq!(
            cookie_header_for(&url).as_deref(),
            Some("plain=1; exact=2")
        );
        // Both are host-only, so a sibling IP does not receive them.
        assert!(cookie_header_for(&Url::parse("http://127.0.0.2/").unwrap()).is_none());
        // Non-host-only subdomain matching does not apply to IP suffixes.
        assert!(cookie_header_for(&Url::parse("http://10.127.0.1/").unwrap()).is_none());
    }

    #[test]
    fn ipv6_host_cookies_match_only_exact_bracket_host() {
        let _guard = cookie_test_guard();
        let url = Url::parse("http://[::1]:8080/").unwrap();
        store_set_cookie(&url, "v6=1; Path=/");
        store_set_cookie(&url, "v6b=2; Domain=[::1]; Path=/");
        store_set_cookie(&url, "v6bad=3; Domain=::2; Path=/");
        assert_eq!(cookie_count(), 2);
        assert_eq!(
            cookie_header_for(&Url::parse("http://[::1]:9999/x").unwrap()).as_deref(),
            Some("v6=1; v6b=2")
        );
        assert!(cookie_header_for(&Url::parse("http://[::2]/").unwrap()).is_none());
    }

    #[test]
    fn default_path_and_path_matching_edges() {
        assert_eq!(default_cookie_path(""), "/");
        assert_eq!(default_cookie_path("/"), "/");
        assert_eq!(default_cookie_path("/a"), "/");
        assert_eq!(default_cookie_path("/a/"), "/a");
        assert_eq!(default_cookie_path("/a/b"), "/a");
        assert_eq!(default_cookie_path("/a/b/"), "/a/b");
        assert_eq!(default_cookie_path("relative"), "/");

        let _guard = cookie_test_guard();
        store_set_cookie(
            &Url::parse("http://example.com/foo/bar").unwrap(),
            "p=1; Path=/foo",
        );
        assert_eq!(
            cookie_header_for(&Url::parse("http://example.com/foo").unwrap()).as_deref(),
            Some("p=1")
        );
        assert_eq!(
            cookie_header_for(&Url::parse("http://example.com/foo/").unwrap()).as_deref(),
            Some("p=1")
        );
        assert_eq!(
            cookie_header_for(&Url::parse("http://example.com/foo/baz").unwrap()).as_deref(),
            Some("p=1")
        );
        assert!(cookie_header_for(&Url::parse("http://example.com/foobar").unwrap()).is_none());
        assert!(cookie_header_for(&Url::parse("http://example.com/").unwrap()).is_none());
    }

    #[test]
    fn max_age_precedence_over_expires() {
        let _guard = cookie_test_guard();
        let url = Url::parse("http://example.com/").unwrap();
        // Past Expires but positive Max-Age: Max-Age wins, cookie lives.
        store_set_cookie(
            &url,
            "alive=1; Path=/; Expires=Thu, 01 Jan 1970 00:00:00 GMT; Max-Age=3600",
        );
        assert_eq!(cookie_header_for(&url).as_deref(), Some("alive=1"));
        // Future Expires but Max-Age=0: Max-Age wins, cookie deleted.
        store_set_cookie(
            &url,
            "alive=; Path=/; Expires=Wed, 21 Oct 2037 07:28:00 GMT; Max-Age=0",
        );
        assert_eq!(cookie_count(), 0);
        // Invalid Max-Age falls back to Expires.
        store_set_cookie(
            &url,
            "fallback=2; Path=/; Expires=Wed, 21 Oct 2037 07:28:00 GMT; Max-Age=bogus",
        );
        assert_eq!(cookie_header_for(&url).as_deref(), Some("fallback=2"));
    }

    #[test]
    fn overwrite_preserves_order_and_replaces_attributes() {
        let _guard = cookie_test_guard();
        let url = Url::parse("http://example.com/").unwrap();
        store_set_cookie(&url, "a=1; Path=/");
        store_set_cookie(&url, "b=2; Path=/");
        // Overwrite `a`; RFC 6265 keeps its original creation time so it stays first.
        store_set_cookie(&url, "a=3; Path=/; HttpOnly; Max-Age=3600");
        assert_eq!(cookie_count(), 2);
        assert_eq!(cookie_header_for(&url).as_deref(), Some("a=3; b=2"));
        let exported = export_cookies();
        let a_line = exported.iter().find(|l| l.starts_with("a=")).unwrap();
        assert!(a_line.contains("HttpOnly"), "{a_line}");
        assert!(a_line.contains("Expires="), "{a_line}");
    }

    #[test]
    fn deletion_requires_matching_name_domain_and_path() {
        let _guard = cookie_test_guard();
        let url = Url::parse("http://example.com/").unwrap();
        store_set_cookie(&url, "keep=1; Path=/app");
        // Expired cookie on a different path does not delete the /app cookie.
        store_set_cookie(
            &url,
            "keep=; Path=/; Expires=Thu, 01 Jan 1970 00:00:00 GMT",
        );
        assert_eq!(
            cookie_header_for(&Url::parse("http://example.com/app/x").unwrap()).as_deref(),
            Some("keep=1")
        );
        // Same identity deletes it.
        store_set_cookie(
            &url,
            "keep=; Path=/app; Expires=Thu, 01 Jan 1970 00:00:00 GMT",
        );
        assert_eq!(cookie_count(), 0);
        assert!(cookie_header_for(&url).is_none());
    }

    #[test]
    fn robust_cookie_date_parsing_and_formatting() {
        let rfc1123 = parse_http_date("Sun, 06 Nov 1994 08:49:37 GMT").unwrap();
        let rfc850 = parse_http_date("Sunday, 06-Nov-94 08:49:37 GMT").unwrap();
        let asctime = parse_http_date("Sun Nov  6 08:49:37 1994").unwrap();
        assert_eq!(rfc1123, 784111777);
        assert_eq!(rfc850, rfc1123);
        assert_eq!(asctime, rfc1123);
        assert_eq!(format_http_date(784111777), "Sun, 06 Nov 1994 08:49:37 GMT");
        assert_eq!(
            format_http_date(parse_http_date("Wed, 21 Oct 2015 07:28:00 GMT").unwrap() as u64),
            "Wed, 21 Oct 2015 07:28:00 GMT"
        );
        // Two-digit year windows per RFC 6265.
        assert_eq!(
            format_http_date(parse_http_date("01 Jan 70 00:00:00 GMT").unwrap() as u64),
            "Thu, 01 Jan 1970 00:00:00 GMT"
        );
        assert_eq!(
            format_http_date(parse_http_date("01 Jan 69 00:00:00 GMT").unwrap() as u64),
            "Tue, 01 Jan 2069 00:00:00 GMT"
        );
        // Invalid dates.
        assert!(parse_http_date("31 Feb 2020 00:00:00 GMT").is_none());
        assert!(parse_http_date("01 Jan 1600 00:00:00 GMT").is_none());
        assert!(parse_http_date("Wed, 21 Oct 2015 25:28:00 GMT").is_none());
        assert!(parse_http_date("Wed, 21 Foo 2015 07:28:00 GMT").is_none());
        assert!(parse_http_date("garbage").is_none());
    }

    #[test]
    fn expired_cookie_lines_are_ignored_on_import() {
        let _guard = cookie_test_guard();
        let lines = vec![
            "a=1; Domain=imp.test; HostOnly; Path=/; Expires=Thu, 01 Jan 1970 00:00:00 GMT".to_string(),
            "b=2; Domain=imp.test; HostOnly; Path=/; Max-Age=0".to_string(),
            "c=3; Domain=imp.test; HostOnly; Path=/; Expires=Wed, 21 Oct 2037 07:28:00 GMT".to_string(),
            "malformed line".to_string(),
            "d=4; Path=/".to_string(), // missing Domain is skipped
        ];
        import_cookies(&lines);
        assert_eq!(cookie_count(), 1);
        assert_eq!(
            cookie_header_for(&Url::parse("http://imp.test/").unwrap()).as_deref(),
            Some("c=3")
        );
    }

    // ---- HTTP response cache tests ----------------------------------------

    use std::sync::atomic::AtomicUsize;

    static CACHE_TEST_LOCK: Mutex<()> = Mutex::new(());

    struct CacheTestGuard {
        _guard: std::sync::MutexGuard<'static, ()>,
        _cookie_guard: std::sync::MutexGuard<'static, ()>,
    }

    impl Drop for CacheTestGuard {
        fn drop(&mut self) {
            clear_cache();
            clear_cookies();
        }
    }

    fn cache_test_guard() -> CacheTestGuard {
        let guard = CACHE_TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let cookie_guard = COOKIE_TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        clear_cache();
        clear_cookies();
        CacheTestGuard {
            _guard: guard,
            _cookie_guard: cookie_guard,
        }
    }

    fn fetch_req(
        url: &Url,
        method: &str,
        headers: &[(&str, &str)],
    ) -> Result<HttpResponse, NetError> {
        let mut req = HttpRequest::new(url.clone(), method).timeout(Duration::from_secs(5));
        for (name, value) in headers {
            req = req.header(name, value);
        }
        fetch_request(&req, None)
    }

    fn serve_counting_full(
        responses: Vec<Vec<u8>>,
    ) -> (u16, Arc<AtomicUsize>, mpsc::Receiver<Vec<u8>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (tx, rx) = mpsc::channel();
        let hits = Arc::new(AtomicUsize::new(0));
        let hits_thread = Arc::clone(&hits);
        thread::spawn(move || {
            for response in responses {
                let (mut stream, _) = listener.accept().unwrap();
                hits_thread.fetch_add(1, Ordering::SeqCst);
                let _ = stream.set_read_timeout(Some(Duration::from_millis(1000)));
                let mut request = Vec::new();
                let mut buf = [0u8; 4096];
                let mut header_end = None;
                let mut content_length = 0usize;
                loop {
                    match stream.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            request.extend_from_slice(&buf[..n]);
                            if header_end.is_none() {
                                if let Some(pos) = find_bytes(&request, b"\r\n\r\n") {
                                    header_end = Some(pos + 4);
                                    let head = String::from_utf8_lossy(&request[..pos])
                                        .to_ascii_lowercase();
                                    for line in head.split("\r\n") {
                                        if let Some(v) = line.strip_prefix("content-length:") {
                                            content_length = v.trim().parse().unwrap_or(0);
                                        }
                                    }
                                }
                            }
                            if let Some(end) = header_end {
                                if request.len() >= end + content_length {
                                    break;
                                }
                            }
                        }
                        Err(_) => break,
                    }
                }
                let _ = tx.send(request);
                stream.write_all(&response).unwrap();
                let _ = stream.flush();
            }
        });
        (port, hits, rx)
    }

    #[test]
    fn cache_fresh_max_age_hit_skips_network() {
        let _guard = cache_test_guard();
        let response = raw_response(
            "200 OK",
            &["Cache-Control: max-age=60", "X-Version: one"],
            b"fresh body",
        );
        let (port, hits, rx) = serve_counting_full(vec![response]);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/fresh")).unwrap();

        let first = fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(first.status, 200);
        assert_eq!(first.body_text(), "fresh body");
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        let _req = rx.recv_timeout(Duration::from_secs(2)).unwrap();

        let second = fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(second.status, 200);
        assert_eq!(second.body_text(), "fresh body");
        assert_eq!(second.header("x-version"), Some("one"));
        assert!(second.header("age").is_some());
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        assert_eq!(cache_stats().hits, 1);
    }

    #[test]
    fn cache_expired_max_age_revalidates() {
        let _guard = cache_test_guard();
        let responses = vec![
            raw_response(
                "200 OK",
                &["Cache-Control: max-age=1", "ETag: \"v1\""],
                b"old body",
            ),
            raw_response(
                "200 OK",
                &["Cache-Control: max-age=60", "ETag: \"v2\""],
                b"new body",
            ),
        ];
        let (port, hits, rx) = serve_counting_full(responses);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/expire")).unwrap();

        let first = fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(first.body_text(), "old body");
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        let _req1 = rx.recv_timeout(Duration::from_secs(2)).unwrap();

        thread::sleep(Duration::from_millis(1100));
        let second = fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(second.status, 200);
        assert_eq!(second.body_text(), "new body");
        assert_eq!(hits.load(Ordering::SeqCst), 2);
        let req2 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let req2 = String::from_utf8_lossy(&req2);
        assert!(req2.starts_with("GET /expire HTTP/1.1\r\n"), "{req2}");
        assert!(req2.contains("\r\nIf-None-Match: \"v1\"\r\n"), "{req2}");

        // The 200 replacement is fresh and served without touching the server.
        let third = fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(third.body_text(), "new body");
        assert_eq!(hits.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn cache_etag_304_returns_cached_body_and_merges_headers() {
        let _guard = cache_test_guard();
        let responses = vec![
            raw_response(
                "200 OK",
                &["ETag: \"abc\"", "X-Generation: one"],
                b"cached body",
            ),
            raw_response(
                "304 Not Modified",
                &[
                    "ETag: \"abc\"",
                    "Cache-Control: max-age=60",
                    "X-Generation: two",
                ],
                b"",
            ),
        ];
        let (port, hits, rx) = serve_counting_full(responses);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/etag")).unwrap();

        let first = fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(first.status, 200);
        assert_eq!(first.body_text(), "cached body");
        let _req1 = rx.recv_timeout(Duration::from_secs(2)).unwrap();

        let second = fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(second.status, 200);
        assert_eq!(second.reason, "OK");
        assert_eq!(second.body_text(), "cached body");
        assert_eq!(second.header("x-generation"), Some("two"));
        assert_eq!(hits.load(Ordering::SeqCst), 2);
        let req2 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let req2 = String::from_utf8_lossy(&req2);
        assert!(req2.contains("\r\nIf-None-Match: \"abc\"\r\n"), "{req2}");

        // 304 refreshed freshness, so a third request is a local cache hit.
        let third = fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(third.status, 200);
        assert_eq!(third.body_text(), "cached body");
        assert_eq!(third.header("x-generation"), Some("two"));
        assert_eq!(hits.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn cache_last_modified_revalidation_sends_if_modified_since() {
        let _guard = cache_test_guard();
        let responses = vec![
            raw_response(
                "200 OK",
                &["Last-Modified: Wed, 21 Oct 2015 07:28:00 GMT"],
                b"lm body",
            ),
            raw_response(
                "304 Not Modified",
                &["Cache-Control: max-age=60"],
                b"",
            ),
        ];
        let (port, hits, rx) = serve_counting_full(responses);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/lm")).unwrap();

        assert_eq!(
            fetch_with(&url, Duration::from_secs(5), 3)
                .unwrap()
                .body_text(),
            "lm body"
        );
        let _req1 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let second = fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(second.status, 200);
        assert_eq!(second.body_text(), "lm body");
        assert_eq!(hits.load(Ordering::SeqCst), 2);
        let req2 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let req2 = String::from_utf8_lossy(&req2);
        assert!(
            req2.contains("\r\nIf-Modified-Since: Wed, 21 Oct 2015 07:28:00 GMT\r\n"),
            "{req2}"
        );
    }

    #[test]
    fn cache_no_store_response_is_not_cached() {
        let _guard = cache_test_guard();
        let responses = vec![
            raw_response(
                "200 OK",
                &["Cache-Control: no-store, max-age=60"],
                b"secret",
            ),
            raw_response("200 OK", &["Cache-Control: max-age=60"], b"second"),
        ];
        let (port, hits, rx) = serve_counting_full(responses);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/no-store")).unwrap();

        assert_eq!(
            fetch_with(&url, Duration::from_secs(5), 3)
                .unwrap()
                .body_text(),
            "secret"
        );
        let first_req = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let _ = first_req;
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        assert_eq!(cache_entry_count(), 0);

        let second = fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(second.body_text(), "second");
        assert_eq!(hits.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn cache_request_no_store_bypasses_cache_and_storage() {
        let _guard = cache_test_guard();
        let responses = vec![
            raw_response("200 OK", &["Cache-Control: max-age=60"], b"cached"),
            raw_response("200 OK", &["Cache-Control: max-age=60"], b"bypass"),
        ];
        let (port, hits, rx) = serve_counting_full(responses);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/req-no-store")).unwrap();

        assert_eq!(
            fetch_with(&url, Duration::from_secs(5), 3)
                .unwrap()
                .body_text(),
            "cached"
        );
        let _req1 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(hits.load(Ordering::SeqCst), 1);

        let bypass = fetch_req(&url, "GET", &[("Cache-Control", "no-store")]).unwrap();
        assert_eq!(bypass.body_text(), "bypass");
        assert_eq!(hits.load(Ordering::SeqCst), 2);
        let _req2 = rx.recv_timeout(Duration::from_secs(2)).unwrap();

        // The no-store request neither read nor replaced the existing entry.
        let again = fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(again.body_text(), "cached");
        assert_eq!(hits.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn cache_post_is_not_cached() {
        let _guard = cache_test_guard();
        let responses = vec![
            raw_response("200 OK", &["Cache-Control: max-age=60"], b"post one"),
            raw_response("200 OK", &["Cache-Control: max-age=60"], b"post two"),
            raw_response("200 OK", &["Cache-Control: max-age=60"], b"get body"),
        ];
        let (port, hits, rx) = serve_counting_full(responses);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/post")).unwrap();

        for expected in ["post one", "post two"] {
            let req = HttpRequest::new(url.clone(), "POST")
                .body(b"payload".to_vec())
                .timeout(Duration::from_secs(5));
            let res = fetch_request(&req, None).unwrap();
            assert_eq!(res.body_text(), expected);
            let _req = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        }
        assert_eq!(hits.load(Ordering::SeqCst), 2);

        // A POST response never seeds the GET cache.
        let get = fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(get.body_text(), "get body");
        assert_eq!(hits.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn cache_request_no_cache_and_max_age_zero_bypass() {
        let _guard = cache_test_guard();
        let responses = vec![
            raw_response("200 OK", &["Cache-Control: max-age=60"], b"v1"),
            raw_response("200 OK", &["Cache-Control: max-age=60"], b"v2"),
            raw_response("200 OK", &["Cache-Control: max-age=60"], b"v3"),
        ];
        let (port, hits, rx) = serve_counting_full(responses);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/bypass")).unwrap();

        assert_eq!(
            fetch_with(&url, Duration::from_secs(5), 3)
                .unwrap()
                .body_text(),
            "v1"
        );
        let _req1 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(hits.load(Ordering::SeqCst), 1);

        let no_cache = fetch_req(&url, "GET", &[("Cache-Control", "no-cache")]).unwrap();
        assert_eq!(no_cache.body_text(), "v2");
        let req2 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(String::from_utf8_lossy(&req2).contains("\r\nCache-Control: no-cache\r\n"));
        assert_eq!(hits.load(Ordering::SeqCst), 2);

        let max_age_zero =
            fetch_req(&url, "GET", &[("Cache-Control", "max-age=0")]).unwrap();
        assert_eq!(max_age_zero.body_text(), "v3");
        let _req3 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(hits.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn cache_set_cookie_response_is_not_cached() {
        let _guard = cache_test_guard();
        let responses = vec![
            raw_response(
                "200 OK",
                &[
                    "Cache-Control: max-age=60",
                    "Set-Cookie: sid=1; Path=/other",
                ],
                b"first",
            ),
            raw_response("200 OK", &["Cache-Control: max-age=60"], b"second"),
        ];
        let (port, hits, rx) = serve_counting_full(responses);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/page")).unwrap();
        assert!(cookie_header_for(&url).is_none());

        assert_eq!(
            fetch_with(&url, Duration::from_secs(5), 3)
                .unwrap()
                .body_text(),
            "first"
        );
        let _req1 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        assert_eq!(cache_entry_count(), 0);

        // Even though the cookie does not apply to /page, Set-Cookie blocks storage.
        let second = fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(second.body_text(), "second");
        assert_eq!(hits.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn cache_cookie_requests_bypass_cache() {
        let _guard = cache_test_guard();
        let responses = vec![
            raw_response("200 OK", &["Cache-Control: max-age=60"], b"no cookie"),
            raw_response("200 OK", &["Cache-Control: max-age=60"], b"caller cookie"),
            raw_response("200 OK", &["Cache-Control: max-age=60"], b"jar cookie"),
        ];
        let (port, hits, rx) = serve_counting_full(responses);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/cookies")).unwrap();

        assert_eq!(
            fetch_with(&url, Duration::from_secs(5), 3)
                .unwrap()
                .body_text(),
            "no cookie"
        );
        let _req1 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(hits.load(Ordering::SeqCst), 1);

        let caller_cookie = fetch_req(&url, "GET", &[("Cookie", "a=1")]).unwrap();
        assert_eq!(caller_cookie.body_text(), "caller cookie");
        let _req2 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(hits.load(Ordering::SeqCst), 2);

        store_set_cookie(
            &Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap(),
            "jar=1; Path=/",
        );
        let jar_cookie = fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(jar_cookie.body_text(), "jar cookie");
        let req3 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(String::from_utf8_lossy(&req3).contains("\r\nCookie: jar=1\r\n"));
        assert_eq!(hits.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn cache_authorization_requests_bypass_cache() {
        let _guard = cache_test_guard();
        let responses = vec![
            raw_response("200 OK", &["Cache-Control: max-age=60"], b"auth one"),
            raw_response("200 OK", &["Cache-Control: max-age=60"], b"auth two"),
        ];
        let (port, hits, rx) = serve_counting_full(responses);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/private")).unwrap();

        let first = fetch_req(&url, "GET", &[("Authorization", "Bearer x")]).unwrap();
        assert_eq!(first.body_text(), "auth one");
        let _req1 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let second = fetch_req(&url, "GET", &[("Authorization", "Bearer x")]).unwrap();
        assert_eq!(second.body_text(), "auth two");
        let _req2 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(hits.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn cache_only_if_cached_uses_fresh_entry_or_errors() {
        let _guard = cache_test_guard();
        let response = raw_response(
            "200 OK",
            &["Cache-Control: max-age=60"],
            b"only cached",
        );
        let (port, hits, rx) = serve_counting_full(vec![response]);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/oic")).unwrap();

        assert_eq!(
            fetch_with(&url, Duration::from_secs(5), 3)
                .unwrap()
                .body_text(),
            "only cached"
        );
        let _req = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(hits.load(Ordering::SeqCst), 1);

        let hit = fetch_req(&url, "GET", &[("Cache-Control", "only-if-cached")]).unwrap();
        assert_eq!(hit.body_text(), "only cached");
        assert_eq!(hits.load(Ordering::SeqCst), 1);

        let missing = Url::parse(&format!("http://127.0.0.1:{port}/missing")).unwrap();
        let err = fetch_req(&missing, "GET", &[("Cache-Control", "only-if-cached")])
            .unwrap_err();
        assert!(matches!(err, NetError::Io(ref m) if m.contains("only-if-cached")), "{err:?}");
    }

    #[test]
    fn cache_clear_cache_removes_entries() {
        let _guard = cache_test_guard();
        let responses = vec![
            raw_response("200 OK", &["Cache-Control: max-age=60"], b"one"),
            raw_response("200 OK", &["Cache-Control: max-age=60"], b"two"),
        ];
        let (port, hits, rx) = serve_counting_full(responses);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/clear")).unwrap();

        assert_eq!(
            fetch_with(&url, Duration::from_secs(5), 3)
                .unwrap()
                .body_text(),
            "one"
        );
        let _req1 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        assert_eq!(cache_entry_count(), 1);
        assert!(cache_byte_size() > 0);

        clear_cache();
        assert_eq!(cache_entry_count(), 0);
        assert_eq!(cache_byte_size(), 0);
        assert_eq!(cache_stats(), CacheStats::default());

        let second = fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(second.body_text(), "two");
        assert_eq!(hits.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn cache_head_and_get_handling() {
        let _guard = cache_test_guard();
        let responses = vec![
            raw_response(
                "200 OK",
                &["Cache-Control: max-age=60", "Content-Type: text/plain"],
                b"get body",
            ),
            b"HTTP/1.1 200 OK\r\nContent-Length: 12\r\nCache-Control: max-age=60\r\nContent-Type: text/plain\r\n\r\n"
                .to_vec(),
            raw_response(
                "200 OK",
                &["Cache-Control: max-age=60", "Content-Type: text/plain"],
                b"hello",
            ),
        ];
        let (port, hits, rx) = serve_counting_full(responses);
        let url_a = Url::parse(&format!("http://127.0.0.1:{port}/a")).unwrap();
        let url_b = Url::parse(&format!("http://127.0.0.1:{port}/b")).unwrap();

        let get_a = fetch_with(&url_a, Duration::from_secs(5), 3).unwrap();
        assert_eq!(get_a.body_text(), "get body");
        let _req1 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(hits.load(Ordering::SeqCst), 1);

        // HEAD can be satisfied from a fresh cached GET, with an empty body.
        let head_a = fetch_req(&url_a, "HEAD", &[]).unwrap();
        assert_eq!(head_a.status, 200);
        assert!(head_a.body.is_empty());
        assert_eq!(head_a.header("content-length"), Some("8"));
        assert_eq!(hits.load(Ordering::SeqCst), 1);

        // First HEAD of a new URL reaches the server and is cached by itself.
        let head_b = fetch_req(&url_b, "HEAD", &[]).unwrap();
        assert_eq!(head_b.status, 200);
        assert!(head_b.body.is_empty());
        assert_eq!(head_b.header("content-length"), Some("12"));
        let _req2 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(hits.load(Ordering::SeqCst), 2);

        let head_b_again = fetch_req(&url_b, "HEAD", &[]).unwrap();
        assert_eq!(head_b_again.status, 200);
        assert!(head_b_again.body.is_empty());
        assert_eq!(head_b_again.header("content-length"), Some("12"));
        assert_eq!(hits.load(Ordering::SeqCst), 2);

        // HEAD metadata is not reused for GET requests, and carries no body.
        let get_b = fetch_with(&url_b, Duration::from_secs(5), 3).unwrap();
        assert_eq!(get_b.body_text(), "hello");
        let req3 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(String::from_utf8_lossy(&req3).starts_with("GET /b HTTP/1.1\r\n"));
        assert_eq!(hits.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn cache_vary_key_and_vary_star() {
        let _guard = cache_test_guard();
        let responses = vec![
            raw_response(
                "200 OK",
                &["Cache-Control: max-age=60", "Vary: Accept-Language"],
                b"english",
            ),
            raw_response(
                "200 OK",
                &["Cache-Control: max-age=60", "Vary: Accept-Language"],
                b"french",
            ),
            raw_response("200 OK", &["Cache-Control: max-age=60", "Vary: *"], b"star one"),
            raw_response("200 OK", &["Cache-Control: max-age=60", "Vary: *"], b"star two"),
        ];
        let (port, hits, rx) = serve_counting_full(responses);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/vary")).unwrap();

        let en = fetch_req(&url, "GET", &[("Accept-Language", "en")]).unwrap();
        assert_eq!(en.body_text(), "english");
        let _req1 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(hits.load(Ordering::SeqCst), 1);

        let en_again = fetch_req(&url, "GET", &[("Accept-Language", "en")]).unwrap();
        assert_eq!(en_again.body_text(), "english");
        assert_eq!(hits.load(Ordering::SeqCst), 1);

        let fr = fetch_req(&url, "GET", &[("Accept-Language", "fr")]).unwrap();
        assert_eq!(fr.body_text(), "french");
        let _req2 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(hits.load(Ordering::SeqCst), 2);

        let fr_again = fetch_req(&url, "GET", &[("Accept-Language", "fr")]).unwrap();
        assert_eq!(fr_again.body_text(), "french");
        assert_eq!(hits.load(Ordering::SeqCst), 2);

        let star_url = Url::parse(&format!("http://127.0.0.1:{port}/star")).unwrap();
        assert_eq!(
            fetch_with(&star_url, Duration::from_secs(5), 3)
                .unwrap()
                .body_text(),
            "star one"
        );
        let _req3 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(
            fetch_with(&star_url, Duration::from_secs(5), 3)
                .unwrap()
                .body_text(),
            "star two"
        );
        let _req4 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(hits.load(Ordering::SeqCst), 4);
    }

    #[test]
    fn cache_cached_redirect_follows_to_cached_target() {
        let _guard = cache_test_guard();
        let responses = vec![
            b"HTTP/1.1 301 Moved Permanently\r\nLocation: /target\r\nCache-Control: max-age=60\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                .to_vec(),
            raw_response("200 OK", &["Cache-Control: max-age=60"], b"target body"),
        ];
        let (port, hits, rx) = serve_counting_full(responses);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/redirect")).unwrap();

        let first = fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(first.status, 200);
        assert_eq!(first.body_text(), "target body");
        assert_eq!(
            first.final_url.to_string(),
            format!("http://127.0.0.1:{port}/target")
        );
        let req1 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(String::from_utf8_lossy(&req1).starts_with("GET /redirect HTTP/1.1\r\n"));
        let req2 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(String::from_utf8_lossy(&req2).starts_with("GET /target HTTP/1.1\r\n"));
        assert_eq!(hits.load(Ordering::SeqCst), 2);

        // Both the 301 hop and its target are served from cache.
        let second = fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(second.status, 200);
        assert_eq!(second.body_text(), "target body");
        assert_eq!(
            second.final_url.to_string(),
            format!("http://127.0.0.1:{port}/target")
        );
        assert_eq!(hits.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn cache_unsafe_method_invalidates_stored_get() {
        let _guard = cache_test_guard();
        let responses = vec![
            raw_response("200 OK", &["Cache-Control: max-age=60"], b"before"),
            raw_response("200 OK", &["Cache-Control: max-age=60"], b"posted"),
            raw_response("200 OK", &["Cache-Control: max-age=60"], b"after"),
        ];
        let (port, hits, rx) = serve_counting_full(responses);
        let url = Url::parse(&format!("http://127.0.0.1:{port}/resource")).unwrap();

        assert_eq!(
            fetch_with(&url, Duration::from_secs(5), 3)
                .unwrap()
                .body_text(),
            "before"
        );
        let _req1 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let post = HttpRequest::new(url.clone(), "POST")
            .body(b"change".to_vec())
            .timeout(Duration::from_secs(5));
        assert_eq!(fetch_request(&post, None).unwrap().body_text(), "posted");
        let _req2 = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(hits.load(Ordering::SeqCst), 2);

        let after = fetch_with(&url, Duration::from_secs(5), 3).unwrap();
        assert_eq!(after.body_text(), "after");
        assert_eq!(hits.load(Ordering::SeqCst), 3);
    }
}
