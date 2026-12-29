use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UrlError {
    Empty,
    MissingScheme,
    InvalidScheme,
    InvalidHost,
    InvalidPort,
    InvalidUrl,
}

impl fmt::Display for UrlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UrlError::Empty => write!(f, "empty address"),
            UrlError::MissingScheme => write!(f, "missing scheme"),
            UrlError::InvalidScheme => write!(f, "invalid scheme"),
            UrlError::InvalidHost => write!(f, "invalid host"),
            UrlError::InvalidPort => write!(f, "invalid port"),
            UrlError::InvalidUrl => write!(f, "invalid URL"),
        }
    }
}

impl std::error::Error for UrlError {}

/// A parsed URL. This is intentionally small and dependency-free: enough for
/// browser navigation, request building and redirect resolution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Url {
    pub scheme: String,
    pub host: String,
    pub port: Option<u16>,
    pub path: String,
    pub query: Option<String>,
    pub fragment: Option<String>,
    pub has_authority: bool,
    pub username: String,
    pub password: Option<String>,
}

impl Url {
    pub fn parse(input: &str) -> Result<Self, UrlError> {
        let input = input.trim();
        if input.is_empty() {
            return Err(UrlError::Empty);
        }
        let (scheme, rest) = input.split_once(':').ok_or(UrlError::MissingScheme)?;
        if !is_valid_scheme(scheme) {
            return Err(UrlError::InvalidScheme);
        }
        let scheme = scheme.to_ascii_lowercase();
        let special = is_special_scheme(&scheme);

        let normalized_rest = if special {
            Some(normalize_special_rest(rest, &scheme))
        } else {
            None
        };
        let rest = normalized_rest.as_deref().unwrap_or(rest);

        if let Some(after) = rest.strip_prefix("//") {
            let authority_end = after
                .find(|c| matches!(c, '/' | '?' | '#'))
                .unwrap_or(after.len());
            let authority = &after[..authority_end];
            let tail = &after[authority_end..];
            let (username, password, host, port) = if authority.is_empty() && scheme == "file" {
                (String::new(), None, String::new(), None)
            } else {
                parse_authority(authority)?
            };
            if host.is_empty() && matches!(scheme.as_str(), "http" | "https") {
                return Err(UrlError::InvalidHost);
            }
            let (path, query, fragment) = parse_tail(tail, true);
            let path = encode_url_part(&path, EncodePart::Path);
            let query = query.map(|q| {
                encode_url_part(
                    &q,
                    EncodePart::Query {
                        special: is_special_scheme(&scheme),
                    },
                )
            });
            let fragment = fragment.map(|f| encode_url_part(&f, EncodePart::Fragment));
            Ok(Url {
                scheme,
                host,
                port,
                path,
                query,
                fragment,
                has_authority: true,
                username,
                password,
            })
        } else {
            let (path, query, fragment) = parse_tail(rest, false);
            if path.is_empty() && query.is_none() && fragment.is_none() {
                return Err(UrlError::InvalidUrl);
            }
            // Opaque (no-authority) paths such as `data:`/`blob:` use the
            // minimal C0-control percent-encode set, preserving punctuation.
            let path = encode_url_part(&path, EncodePart::Opaque);
            let query = query.map(|q| {
                encode_url_part(
                    &q,
                    EncodePart::Query {
                        special: is_special_scheme(&scheme),
                    },
                )
            });
            let fragment = fragment.map(|f| encode_url_part(&f, EncodePart::Fragment));
            Ok(Url {
                scheme,
                host: String::new(),
                port: None,
                path,
                query,
                fragment,
                has_authority: false,
                username: String::new(),
                password: None,
            })
        }
    }

    pub fn is_default_port(&self) -> bool {
        matches!(
            (self.scheme.as_str(), self.port),
            ("http", Some(80))
                | ("https", Some(443))
                | ("ws", Some(80))
                | ("wss", Some(443))
                | ("ftp", Some(21))
        )
    }

    pub fn effective_port(&self) -> Option<u16> {
        self.port.or(match self.scheme.as_str() {
            "http" | "ws" => Some(80),
            "https" | "wss" => Some(443),
            "ftp" => Some(21),
            _ => None,
        })
    }

    /// Parsed query string pairs, with `+` treated as space and percent
    /// escapes decoded. Empty query yields an empty list.
    pub fn query_pairs(&self) -> Vec<(String, String)> {
        match &self.query {
            Some(q) => query_pairs(q),
            None => Vec::new(),
        }
    }

    /// Value for the HTTP `Host` header.
    pub fn host_header(&self) -> String {
        match self.port {
            Some(p) if !self.is_default_port() => format!("{}:{}", self.host, p),
            _ => self.host.clone(),
        }
    }

    /// Path + query, as sent in the HTTP request line.
    pub fn request_target(&self) -> String {
        let mut target = if self.path.is_empty() {
            "/".to_string()
        } else if self.has_authority && !self.path.starts_with('/') {
            format!("/{}", self.path)
        } else {
            self.path.clone()
        };
        if let Some(q) = &self.query {
            target.push('?');
            target.push_str(q);
        }
        target
    }

    /// Resolve a possibly-relative reference against this URL.
    pub fn join(&self, reference: &str) -> Result<Url, UrlError> {
        let reference = reference.trim();
        if reference.is_empty() {
            let mut u = self.clone();
            u.fragment = None;
            return Ok(u);
        }
        let special = is_special_scheme(&self.scheme);
        let normalized_reference: Option<String> = if special && reference.contains('\\') {
            let cut = reference
                .find(|c| c == '?' || c == '#')
                .unwrap_or(reference.len());
            let (prefix, suffix) = reference.split_at(cut);
            Some(format!("{}{}", prefix.replace('\\', "/"), suffix))
        } else {
            None
        };
        let reference = normalized_reference.as_deref().unwrap_or(reference);
        if has_uri_scheme(reference) {
            return Url::parse(reference);
        }
        if let Some(rest) = reference.strip_prefix("//") {
            return Url::parse(&format!("{}:{}", self.scheme, format!("//{rest}")));
        }

        let (before_frag, fragment) = match reference.split_once('#') {
            Some((a, b)) => (a, Some(b.to_string())),
            None => (reference, None),
        };
        let (ref_path, ref_query) = match before_frag.split_once('?') {
            Some((a, b)) => (a, Some(b.to_string())),
            None => (before_frag, None),
        };

        let (path, query) = if ref_path.is_empty() {
            (self.path.clone(), ref_query.or_else(|| self.query.clone()))
        } else if ref_path.starts_with('/') {
            (normalize_path(ref_path), ref_query)
        } else {
            let base = if self.path.is_empty() {
                "/".to_string()
            } else {
                self.path.clone()
            };
            let dir = match base.rfind('/') {
                Some(idx) => &base[..=idx],
                None => "/",
            };
            (
                normalize_path(&format!("{dir}{ref_path}")),
                ref_query,
            )
        };

        let path = encode_url_part(&path, EncodePart::Path);
        let query = query.map(|q| {
            encode_url_part(
                &q,
                EncodePart::Query { special },
            )
        });
        let fragment = fragment.map(|f| encode_url_part(&f, EncodePart::Fragment));

        Ok(Url {
            scheme: self.scheme.clone(),
            host: self.host.clone(),
            port: self.port,
            path,
            query,
            fragment,
            has_authority: self.has_authority,
            username: self.username.clone(),
            password: self.password.clone(),
        })
    }
}

impl fmt::Display for Url {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:", self.scheme)?;
        if self.has_authority {
            write!(f, "//")?;
            if !self.username.is_empty() || self.password.is_some() {
                write!(f, "{}", self.username)?;
                if let Some(password) = &self.password {
                    write!(f, ":{password}")?;
                }
                write!(f, "@")?;
            }
            write!(f, "{}", self.host)?;
            if let Some(port) = self.port {
                if !self.is_default_port() {
                    write!(f, ":{port}")?;
                }
            }
            if matches!(self.scheme.as_str(), "foren" | "about") {
                if self.path != "/" {
                    write!(f, "{}", self.path)?;
                }
            } else {
                write!(f, "{}", self.path)?;
            }
        } else {
            write!(f, "{}", self.path)?;
        }
        if let Some(q) = &self.query {
            write!(f, "?{q}")?;
        }
        if let Some(fr) = &self.fragment {
            write!(f, "#{fr}")?;
        }
        Ok(())
    }
}

/// Turn whatever the user typed in the address bar into a URL.
///
/// - Known schemes (`http://`, `https://`, `foren://`, `about:`, ...) are used as-is.
/// - Input that looks like a host (`example.com`, `localhost:3000`, `[::1]`) gets `https://`.
/// - Everything else becomes a search query.
pub fn from_address_bar(input: &str, search_template: &str) -> Result<Url, UrlError> {
    let input = input.trim();
    if input.is_empty() {
        return Err(UrlError::Empty);
    }
    let lower = input.to_ascii_lowercase();
    let known_scheme = lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("foren://")
        || lower.starts_with("about:")
        || lower.starts_with("data:")
        || lower.starts_with("file://");
    if known_scheme || input.contains("://") {
        return Url::parse(input);
    }
    if looks_like_host(input) {
        let authority = input.split(['/', '?', '#']).next().unwrap_or("");
        let hostport = authority
            .rsplit_once('@')
            .map(|(_, h)| h)
            .unwrap_or(authority);
        let host = if hostport.starts_with('[') {
            match hostport.find(']') {
                Some(end) => &hostport[..=end],
                None => hostport,
            }
        } else {
            hostport.split(':').next().unwrap_or(hostport)
        };
        // Routers / dev servers on IP addresses and localhost are almost always plain HTTP.
        let bare_host = host
            .strip_prefix('[')
            .and_then(|h| h.strip_suffix(']'))
            .unwrap_or(host);
        let scheme = if host.eq_ignore_ascii_case("localhost")
            || bare_host.parse::<std::net::IpAddr>().is_ok()
        {
            "http"
        } else {
            "https"
        };
        return Url::parse(&format!("{scheme}://{input}"));
    }
    search(input, search_template)
}

/// Build a search-results URL from a query and a template containing `{query}`.
pub fn search(query: &str, search_template: &str) -> Result<Url, UrlError> {
    let encoded = percent_encode(query.trim());
    if search_template.contains("{query}") {
        Url::parse(&search_template.replace("{query}", &encoded))
    } else {
        Url::parse(&format!(
            "{}{}{}",
            search_template,
            if search_template.contains('?') { "&q=" } else { "?q=" },
            encoded
        ))
    }
}

pub fn percent_encode(input: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => {
                out.push('%');
                out.push(HEX[(byte >> 4) as usize] as char);
                out.push(HEX[(byte & 0x0f) as usize] as char);
            }
        }
    }
    out
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Percent-decode a URL component into raw bytes. Invalid `%` escapes are
/// kept literally; `+` is left untouched (use [`query_pairs`] for
/// form-style `application/x-www-form-urlencoded` decoding).
pub fn percent_decode(input: &str) -> Vec<u8> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_value(bytes[i + 1]), hex_value(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    out
}

/// Lossy UTF-8 percent-decode helper.
pub fn percent_decode_lossy(input: &str) -> String {
    String::from_utf8_lossy(&percent_decode(input)).into_owned()
}

fn decode_query_component(input: &str) -> String {
    let plus_decoded = input.replace('+', " ");
    percent_decode_lossy(&plus_decoded)
}

/// Parse a query string (without leading `?`) into decoded key/value pairs.
/// `+` decodes to space; pairs without `=` get an empty value.
pub fn query_pairs(query: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (key, value) = match pair.split_once('=') {
            Some((k, v)) => (k, v),
            None => (pair, ""),
        };
        out.push((decode_query_component(key), decode_query_component(value)));
    }
    out
}

fn is_valid_scheme(scheme: &str) -> bool {
    let mut chars = scheme.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

fn has_uri_scheme(input: &str) -> bool {
    let Some((scheme, _)) = input.split_once(':') else {
        return false;
    };
    !scheme.is_empty() && is_valid_scheme(scheme)
}

fn looks_like_host(input: &str) -> bool {
    if input.contains(char::is_whitespace) {
        return false;
    }
    let authority = input.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() {
        return false;
    }
    let hostport = authority
        .rsplit_once('@')
        .map(|(_, h)| h)
        .unwrap_or(authority);
    if hostport.starts_with('[') {
        return hostport.contains(']');
    }
    let host = hostport.split(':').next().unwrap_or(hostport);
    if host.eq_ignore_ascii_case("localhost") {
        return true;
    }
    if host.contains('.') && !host.starts_with('.') && !host.ends_with('.') {
        return host.split('.').all(|label| {
            !label.is_empty()
                && label
                    .chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
        });
    }
    false
}

fn is_special_scheme(scheme: &str) -> bool {
    matches!(scheme, "http" | "https" | "ws" | "wss" | "ftp" | "file")
}

/// Normalize a special-scheme URL rest: backslashes in authority/path become
/// slashes, and an authority is implied if the usual `//` is missing.
fn normalize_special_rest(rest: &str, scheme: &str) -> String {
    let cut = rest
        .find(|c| c == '?' || c == '#')
        .unwrap_or(rest.len());
    let (prefix, suffix) = rest.split_at(cut);
    let mut normalized = if prefix.contains('\\') {
        prefix.replace('\\', "/")
    } else {
        prefix.to_string()
    };
    if matches!(scheme, "http" | "https" | "ws" | "wss" | "ftp") {
        if !normalized.starts_with('/') {
            normalized.insert_str(0, "//");
        } else if !normalized.starts_with("//") {
            normalized.insert_str(0, "/");
        }
    } else if scheme == "file" && !normalized.starts_with("//") {
        // file:/path and file:path both mean file:///path (empty host).
        if normalized.starts_with('/') {
            normalized.insert_str(0, "//");
        } else {
            normalized.insert_str(0, "///");
        }
    }
    normalized.push_str(suffix);
    normalized
}

enum EncodePart {
    Path,
    Query { special: bool },
    Fragment,
    Opaque,
}

fn encode_url_part(input: &str, part: EncodePart) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(input.len());
    for &byte in input.as_bytes() {
        let encode = match part {
            EncodePart::Path => {
                byte <= 0x20
                    || byte == 0x7F
                    || byte >= 0x80
                    || matches!(
                        byte,
                        b'"' | b'#' | b'<' | b'>' | b'?' | b'^' | b'`' | b'{' | b'}'
                    )
            }
            EncodePart::Query { special } => {
                byte <= 0x20
                    || byte == 0x7F
                    || byte >= 0x80
                    || matches!(byte, b'"' | b'#' | b'<' | b'>')
                    || (special && byte == b'\'')
            }
            EncodePart::Fragment => {
                byte <= 0x20
                    || byte == 0x7F
                    || byte >= 0x80
                    || matches!(byte, b'"' | b'<' | b'>' | b'`')
            }
            EncodePart::Opaque => byte <= 0x20 || byte == 0x7F || byte >= 0x80,
        };
        if encode {
            out.push('%');
            out.push(HEX[(byte >> 4) as usize] as char);
            out.push(HEX[(byte & 0x0F) as usize] as char);
        } else {
            out.push(byte as char);
        }
    }
    out
}

fn parse_authority(
    authority: &str,
) -> Result<(String, Option<String>, String, Option<u16>), UrlError> {
    if authority.contains(char::is_whitespace) || authority.contains(char::is_control) {
        return Err(UrlError::InvalidHost);
    }
    let (userinfo, hostport) = match authority.rsplit_once('@') {
        Some((userinfo, hostport)) => (Some(userinfo), hostport),
        None => (None, authority),
    };
    let (username, password) = match userinfo {
        Some(info) => match info.split_once(':') {
            Some((user, pass)) => (
                encode_userinfo_part(user),
                Some(encode_userinfo_part(pass)),
            ),
            None => (encode_userinfo_part(info), None),
        },
        None => (String::new(), None),
    };

    let (host_raw, port_str) = if hostport.starts_with('[') {
        match hostport.find(']') {
            Some(end) => {
                let host = &hostport[..=end];
                let rest = &hostport[end + 1..];
                let port = if rest.is_empty() {
                    None
                } else if let Some(p) = rest.strip_prefix(':') {
                    Some(p)
                } else {
                    return Err(UrlError::InvalidPort);
                };
                (host, port)
            }
            None => return Err(UrlError::InvalidHost),
        }
    } else if let Some((h, p)) = hostport.rsplit_once(':') {
        (h, Some(p))
    } else {
        (hostport, None)
    };

    if host_raw.is_empty() {
        return Err(UrlError::InvalidHost);
    }
    if host_raw
        .chars()
        .any(|c| matches!(c, '<' | '>' | '"' | '{' | '}' | '|' | '\\' | '^' | '`'))
    {
        return Err(UrlError::InvalidHost);
    }
    let host = if host_raw.starts_with('[') {
        if !host_raw.ends_with(']') {
            return Err(UrlError::InvalidHost);
        }
        let inner = &host_raw[1..host_raw.len() - 1];
        let addr = inner.parse::<std::net::Ipv6Addr>().map_err(|_| UrlError::InvalidHost)?;
        format!("[{}]", addr)
    } else {
        host_raw.to_ascii_lowercase()
    };

    let port = match port_str {
        None | Some("") => None,
        Some(p) => Some(p.parse::<u16>().map_err(|_| UrlError::InvalidPort)?),
    };

    Ok((username, password, host, port))
}

/// Percent-encode unsafe bytes in a username/password while keeping common
/// userinfo characters (including `:`, used by passwords) readable.
fn encode_userinfo_part(input: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(input.len());
    for &byte in input.as_bytes() {
        let encode = byte <= 0x20
            || byte == 0x7F
            || byte >= 0x80
            || matches!(
                byte,
                b'"' | b'#' | b'<' | b'>' | b'?' | b'`' | b'{' | b'}' | b'/' | b'\\' | b'@' | b'|' | b'^'
            );
        if encode {
            out.push('%');
            out.push(HEX[(byte >> 4) as usize] as char);
            out.push(HEX[(byte & 0x0F) as usize] as char);
        } else {
            out.push(byte as char);
        }
    }
    out
}

fn parse_tail(tail: &str, has_authority: bool) -> (String, Option<String>, Option<String>) {
    let (before_frag, fragment) = match tail.split_once('#') {
        Some((a, b)) => (a, Some(b.to_string())),
        None => (tail, None),
    };
    let (before_query, query) = match before_frag.split_once('?') {
        Some((a, b)) => (a, Some(b.to_string())),
        None => (before_frag, None),
    };
    let path = if before_query.is_empty() {
        if has_authority {
            "/".to_string()
        } else {
            String::new()
        }
    } else if before_query.starts_with('/') {
        normalize_path(before_query)
    } else {
        before_query.to_string()
    };
    (path, query, fragment)
}

fn dot_segment_kind(segment: &str) -> u8 {
    let lower = segment.to_ascii_lowercase();
    match lower.as_str() {
        "." | "%2e" => 1,
        ".." | ".%2e" | "%2e." | "%2e%2e" => 2,
        _ => 0,
    }
}

fn normalize_path(path: &str) -> String {
    if path.is_empty() {
        return String::new();
    }
    if !path.starts_with('/') {
        return path.to_string();
    }
    let raw: Vec<&str> = path[1..].split('/').collect();
    let last_idx = raw.len() - 1;
    let mut segments: Vec<&str> = Vec::new();
    for (idx, segment) in raw.iter().enumerate() {
        let is_last = idx == last_idx;
        match dot_segment_kind(segment) {
            // Single dot: keep a trailing slash when it ends the path.
            1 => {
                if is_last {
                    segments.push("");
                }
            }
            // Double dot: drop the previous segment (never above root).
            2 => {
                if !segments.is_empty() {
                    segments.pop();
                }
                if is_last {
                    segments.push("");
                }
            }
            // Regular (including empty) segments are preserved so repeated
            // slashes in the path survive normalization.
            _ => segments.push(segment),
        }
    }
    let mut out = String::from("/");
    out.push_str(&segments.join("/"));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic_https_url() {
        let url = Url::parse("https://Example.com:443/hello/world?x=1&y=2#top").unwrap();
        assert_eq!(url.scheme, "https");
        assert_eq!(url.host, "example.com");
        assert_eq!(url.port, Some(443));
        assert_eq!(url.path, "/hello/world");
        assert_eq!(url.query.as_deref(), Some("x=1&y=2"));
        assert_eq!(url.fragment.as_deref(), Some("top"));
        assert_eq!(url.to_string(), "https://example.com/hello/world?x=1&y=2#top");
        assert_eq!(url.request_target(), "/hello/world?x=1&y=2");
        assert_eq!(url.host_header(), "example.com");
    }

    #[test]
    fn keeps_non_default_port() {
        let url = Url::parse("http://localhost:8080/a").unwrap();
        assert_eq!(url.port, Some(8080));
        assert_eq!(url.host_header(), "localhost:8080");
        assert_eq!(url.to_string(), "http://localhost:8080/a");
        assert_eq!(url.effective_port(), Some(8080));
    }

    #[test]
    fn empty_path_becomes_slash() {
        let url = Url::parse("https://example.com").unwrap();
        assert_eq!(url.path, "/");
        assert_eq!(url.to_string(), "https://example.com/");
    }

    #[test]
    fn internal_urls_round_trip() {
        let url = Url::parse("foren://settings").unwrap();
        assert_eq!(url.scheme, "foren");
        assert_eq!(url.host, "settings");
        assert_eq!(url.path, "/");
        assert_eq!(url.to_string(), "foren://settings");

        let about = Url::parse("about:blank").unwrap();
        assert_eq!(about.scheme, "about");
        assert_eq!(about.path, "blank");
        assert!(!about.has_authority);
        assert_eq!(about.to_string(), "about:blank");
    }

    #[test]
    fn normalizes_dot_segments() {
        let url = Url::parse("https://example.com/a/b/../c/./d").unwrap();
        assert_eq!(url.path, "/a/c/d");
        assert_eq!(
            Url::parse("https://example.com/a/b/..").unwrap().path,
            "/a/"
        );
    }

    #[test]
    fn parses_ipv6_host() {
        let url = Url::parse("http://[::1]:3000/x").unwrap();
        assert_eq!(url.host, "[::1]");
        assert_eq!(url.port, Some(3000));
        assert_eq!(url.to_string(), "http://[::1]:3000/x");
    }

    #[test]
    fn rejects_bad_urls() {
        assert_eq!(Url::parse("   "), Err(UrlError::Empty));
        assert_eq!(Url::parse("example.com"), Err(UrlError::MissingScheme));
        assert_eq!(Url::parse("1http://x"), Err(UrlError::InvalidScheme));
        assert!(matches!(
            Url::parse("http://example.com:99999/x"),
            Err(UrlError::InvalidPort)
        ));
        assert!(matches!(
            Url::parse("http:///path"),
            Err(UrlError::InvalidHost)
        ));
    }

    #[test]
    fn address_bar_heuristics() {
        let ddg = "https://duckduckgo.com/?q={query}";
        assert_eq!(
            from_address_bar("example.com/path", ddg).unwrap().to_string(),
            "https://example.com/path"
        );
        assert_eq!(
            from_address_bar("localhost:3000", ddg).unwrap().to_string(),
            "http://localhost:3000/"
        );
        assert_eq!(
            from_address_bar("192.168.0.1/index.html", ddg).unwrap().to_string(),
            "http://192.168.0.1/index.html"
        );
        assert_eq!(
            from_address_bar("[::1]:8080", ddg).unwrap().to_string(),
            "http://[::1]:8080/"
        );
        assert_eq!(
            from_address_bar("foren://history", ddg).unwrap().to_string(),
            "foren://history"
        );
        let searched = from_address_bar("rust browser from scratch", ddg).unwrap();
        assert_eq!(searched.host, "duckduckgo.com");
        assert_eq!(searched.query.as_deref(), Some("q=rust%20browser%20from%20scratch"));
        // Single words are searches, not hosts.
        assert_eq!(
            from_address_bar("rust", ddg).unwrap().host,
            "duckduckgo.com"
        );
    }

    #[test]
    fn search_uses_template() {
        let url = search("a&b c/ü", "https://example.org/find?q={query}").unwrap();
        let query = url.query.unwrap();
        assert_eq!(
            query,
            "q=a%26b%20c%2F%C3%BC"
        );
    }

    #[test]
    fn joins_relative_references() {
        let base = Url::parse("https://example.com/dir/page.html?x=1").unwrap();
        assert_eq!(
            base.join("other.html").unwrap().to_string(),
            "https://example.com/dir/other.html"
        );
        assert_eq!(
            base.join("/root").unwrap().to_string(),
            "https://example.com/root"
        );
        assert_eq!(
            base.join("//cdn.example.net/a.js").unwrap().to_string(),
            "https://cdn.example.net/a.js"
        );
        assert_eq!(
            base.join("https://other.org/z").unwrap().to_string(),
            "https://other.org/z"
        );
        assert_eq!(
            base.join("../up?y=2#f").unwrap().to_string(),
            "https://example.com/up?y=2#f"
        );
        assert_eq!(
            base.join("#section").unwrap().to_string(),
            "https://example.com/dir/page.html?x=1#section"
        );
    }

    #[test]
    fn special_scheme_backslashes_are_slashes() {
        let url = Url::parse(r"http:\\example.com\a\b").unwrap();
        assert_eq!(url.host, "example.com");
        assert_eq!(url.path, "/a/b");
        assert_eq!(url.to_string(), "http://example.com/a/b");

        let url = Url::parse(r"https://example.com\dir\page?x=1").unwrap();
        assert_eq!(url.path, "/dir/page");
        assert_eq!(url.query.as_deref(), Some("x=1"));
        assert_eq!(url.to_string(), "https://example.com/dir/page?x=1");

        let url = Url::parse(r"http:/\example.com/x").unwrap();
        assert_eq!(url.to_string(), "http://example.com/x");

        let url = Url::parse(r"http:example.com\path").unwrap();
        assert_eq!(url.to_string(), "http://example.com/path");

        let base = Url::parse("https://example.com/a/b/page").unwrap();
        assert_eq!(
            base.join(r"..\c").unwrap().to_string(),
            "https://example.com/a/c"
        );
        assert_eq!(
            base.join(r"\\cdn.example.net\x").unwrap().to_string(),
            "https://cdn.example.net/x"
        );
    }

    #[test]
    fn special_scheme_single_or_missing_slash_gets_authority() {
        let url = Url::parse("http:example.com/path").unwrap();
        assert_eq!(url.host, "example.com");
        assert_eq!(url.path, "/path");
        assert_eq!(url.to_string(), "http://example.com/path");

        let url = Url::parse("http:/example.com/path").unwrap();
        assert_eq!(url.to_string(), "http://example.com/path");
    }

    #[test]
    fn percent_encodes_path_query_and_fragment() {
        let url = Url::parse("https://example.com/a b/ü?q=hello world&x=ü#frag ment").unwrap();
        assert_eq!(url.path, "/a%20b/%C3%BC");
        assert_eq!(url.query.as_deref(), Some("q=hello%20world&x=%C3%BC"));
        assert_eq!(url.fragment.as_deref(), Some("frag%20ment"));
        assert_eq!(
            url.to_string(),
            "https://example.com/a%20b/%C3%BC?q=hello%20world&x=%C3%BC#frag%20ment"
        );

        // Existing percent escapes and reserved characters survive unchanged.
        let url =
            Url::parse("https://example.com/a%2Fb/c?x=%20&y=a=b&z=a+b#f%2Fg").unwrap();
        assert_eq!(url.path, "/a%2Fb/c");
        assert_eq!(url.query.as_deref(), Some("x=%20&y=a=b&z=a+b"));
        assert_eq!(url.fragment.as_deref(), Some("f%2Fg"));

        // Control characters are encoded too; special queries encode apostrophes.
        let url = Url::parse("https://example.com/a\tb?q=x\ny#z\rw").unwrap();
        assert_eq!(url.path, "/a%09b");
        assert_eq!(url.query.as_deref(), Some("q=x%0Ay"));
        assert_eq!(url.fragment.as_deref(), Some("z%0Dw"));
        assert_eq!(
            Url::parse("https://example.com/?q=it's")
                .unwrap()
                .query
                .as_deref(),
            Some("q=it%27s")
        );
    }

    #[test]
    fn dot_segments_recognize_percent_encoded_dots() {
        assert_eq!(
            Url::parse("https://example.com/a/%2e%2e/b").unwrap().path,
            "/b"
        );
        assert_eq!(
            Url::parse("https://example.com/a/%2E/b").unwrap().path,
            "/a/b"
        );
        assert_eq!(
            Url::parse("https://example.com/a/b/.%2e").unwrap().path,
            "/a/"
        );
        assert_eq!(
            Url::parse("https://example.com/a/%2e./b").unwrap().path,
            "/b"
        );
        let base = Url::parse("https://example.com/a/b/page").unwrap();
        assert_eq!(
            base.join("../%2e/x").unwrap().path,
            "/a/x"
        );
    }

    #[test]
    fn empty_query_and_fragment_are_preserved() {
        let q = Url::parse("https://example.com/p?").unwrap();
        assert_eq!(q.query.as_deref(), Some(""));
        assert!(q.fragment.is_none());
        assert_eq!(q.to_string(), "https://example.com/p?");
        assert_eq!(q.request_target(), "/p?");

        let f = Url::parse("https://example.com/p#").unwrap();
        assert_eq!(f.fragment.as_deref(), Some(""));
        assert!(f.query.is_none());
        assert_eq!(f.to_string(), "https://example.com/p#");

        let both = Url::parse("https://example.com/p?#").unwrap();
        assert_eq!(both.query.as_deref(), Some(""));
        assert_eq!(both.fragment.as_deref(), Some(""));
        assert_eq!(both.to_string(), "https://example.com/p?#");

        let base = Url::parse("https://example.com/dir/page?x=1#old").unwrap();
        assert_eq!(
            base.join("?").unwrap().to_string(),
            "https://example.com/dir/page?"
        );
        assert_eq!(
            base.join("#").unwrap().to_string(),
            "https://example.com/dir/page?x=1#"
        );
    }

    #[test]
    fn parses_and_displays_userinfo() {
        let url = Url::parse("https://user:pass@example.com:8443/a").unwrap();
        assert_eq!(url.username, "user");
        assert_eq!(url.password.as_deref(), Some("pass"));
        assert_eq!(url.host, "example.com");
        assert_eq!(url.port, Some(8443));
        assert_eq!(url.path, "/a");
        assert_eq!(url.to_string(), "https://user:pass@example.com:8443/a");
        assert_eq!(url.request_target(), "/a");
        assert_eq!(url.host_header(), "example.com:8443");

        let url = Url::parse("http://alice@example.com/x").unwrap();
        assert_eq!(url.username, "alice");
        assert!(url.password.is_none());
        assert_eq!(url.to_string(), "http://alice@example.com/x");

        let url = Url::parse("http://u:p:q@example.com/").unwrap();
        assert_eq!(url.username, "u");
        assert_eq!(url.password.as_deref(), Some("p:q"));
        assert_eq!(url.to_string(), "http://u:p:q@example.com/");
    }

    #[test]
    fn relative_join_preserves_userinfo() {
        let base = Url::parse("https://user:pass@example.com:8443/a/b").unwrap();
        let joined = base.join("c").unwrap();
        assert_eq!(joined.username, "user");
        assert_eq!(joined.password.as_deref(), Some("pass"));
        assert_eq!(
            joined.to_string(),
            "https://user:pass@example.com:8443/a/c"
        );
        let other = base.join("//other.example.com/x").unwrap();
        assert!(other.username.is_empty());
        assert!(other.password.is_none());
        assert_eq!(other.to_string(), "https://other.example.com/x");
    }

    #[test]
    fn ipv6_brackets_and_default_port_elision() {
        let url = Url::parse("http://[::1]:80/x").unwrap();
        assert_eq!(url.host, "[::1]");
        assert_eq!(url.port, Some(80));
        assert_eq!(url.to_string(), "http://[::1]/x");

        let url = Url::parse("https://[::1]:443/x").unwrap();
        assert_eq!(url.port, Some(443));
        assert_eq!(url.to_string(), "https://[::1]/x");

        let url = Url::parse("http://example.com:80/a").unwrap();
        assert_eq!(url.to_string(), "http://example.com/a");
        assert_eq!(url.host_header(), "example.com");

        let url = Url::parse("https://example.com:443/a").unwrap();
        assert_eq!(url.to_string(), "https://example.com/a");
        assert_eq!(url.host_header(), "example.com");

        // Default port is only elided for the matching scheme.
        let url = Url::parse("https://example.com:80/a").unwrap();
        assert_eq!(url.to_string(), "https://example.com:80/a");
        assert_eq!(url.host_header(), "example.com:80");

        let url = Url::parse("http://user:pass@[::1]:80/x").unwrap();
        assert_eq!(url.to_string(), "http://user:pass@[::1]/x");
    }

    #[test]
    fn relative_resolution_query_fragment_and_file_base() {
        let base = Url::parse("https://example.com/a/b/file.html?old=1#frag").unwrap();
        assert_eq!(
            base.join("?q=2").unwrap().to_string(),
            "https://example.com/a/b/file.html?q=2"
        );
        assert_eq!(
            base.join("#new").unwrap().to_string(),
            "https://example.com/a/b/file.html?old=1#new"
        );
        assert_eq!(
            base.join("../up").unwrap().to_string(),
            "https://example.com/a/up"
        );
        assert_eq!(
            base.join("./same").unwrap().to_string(),
            "https://example.com/a/b/same"
        );
        assert_eq!(
            base.join("../../top").unwrap().to_string(),
            "https://example.com/top"
        );
        assert_eq!(
            base.join("../../../beyond").unwrap().to_string(),
            "https://example.com/beyond"
        );
        assert_eq!(
            base.join("sub/").unwrap().to_string(),
            "https://example.com/a/b/sub/"
        );

        let dir_base = Url::parse("https://example.com/dir/").unwrap();
        assert_eq!(
            dir_base.join("x").unwrap().to_string(),
            "https://example.com/dir/x"
        );
        let file_base = Url::parse("https://example.com/file").unwrap();
        assert_eq!(
            file_base.join("x").unwrap().to_string(),
            "https://example.com/x"
        );
    }

    #[test]
    fn join_encodes_reference_components() {
        let base = Url::parse("https://example.com/dir/page").unwrap();
        let joined = base.join("a b?q=ü#f g").unwrap();
        assert_eq!(joined.path, "/dir/a%20b");
        assert_eq!(joined.query.as_deref(), Some("q=%C3%BC"));
        assert_eq!(joined.fragment.as_deref(), Some("f%20g"));
        assert_eq!(
            joined.to_string(),
            "https://example.com/dir/a%20b?q=%C3%BC#f%20g"
        );
    }

    #[test]
    fn protocol_relative_reference_with_port_elides_default() {
        let base = Url::parse("https://example.com/a/b").unwrap();
        let joined = base.join("//cdn.example.net:443/x").unwrap();
        assert_eq!(joined.host, "cdn.example.net");
        assert_eq!(joined.port, Some(443));
        assert_eq!(joined.to_string(), "https://cdn.example.net/x");
    }

    #[test]
    fn userinfo_empty_password_and_empty_username() {
        let url = Url::parse("http://user:@example.com/").unwrap();
        assert_eq!(url.username, "user");
        assert_eq!(url.password.as_deref(), Some(""));
        assert_eq!(url.to_string(), "http://user:@example.com/");

        let url = Url::parse("http://:secret@example.com/").unwrap();
        assert!(url.username.is_empty());
        assert_eq!(url.password.as_deref(), Some("secret"));
        assert_eq!(url.to_string(), "http://:secret@example.com/");
    }

    #[test]
    fn reserved_query_and_fragment_characters_are_preserved() {
        let url =
            Url::parse("https://example.com:443/a?x=a/b:c?d&e=f#g#h").unwrap();
        assert_eq!(url.query.as_deref(), Some("x=a/b:c?d&e=f"));
        assert_eq!(url.fragment.as_deref(), Some("g#h"));
        assert_eq!(
            url.to_string(),
            "https://example.com/a?x=a/b:c?d&e=f#g#h"
        );
    }

    // ---- WHATWG edge-case additions ---------------------------------------

    #[test]
    fn percent_decode_handles_valid_invalid_and_utf8() {
        assert_eq!(percent_decode("hello%20world"), b"hello world");
        assert_eq!(percent_decode("%C3%BC"), "ü".as_bytes());
        assert_eq!(percent_decode("a+b"), b"a+b");
        assert_eq!(percent_decode("%zz%2"), b"%zz%2");
        assert_eq!(percent_decode("%"), b"%");
        assert_eq!(percent_decode("%2f"), b"/");
        assert_eq!(percent_decode_lossy("%E2%82%AC"), "€");
        assert_eq!(percent_encode("a b&c/ü"), "a%20b%26c%2F%C3%BC");
        let encoded = percent_encode("a b&c/ü");
        assert_eq!(percent_decode(&encoded), "a b&c/ü".as_bytes());
    }

    #[test]
    fn query_pairs_decodes_form_and_percent_escapes() {
        let pairs = query_pairs("a=1&b=hello+world&c=%C3%BC&d&e=a=b&empty=&=v&");
        assert_eq!(
            pairs,
            vec![
                ("a".to_string(), "1".to_string()),
                ("b".to_string(), "hello world".to_string()),
                ("c".to_string(), "ü".to_string()),
                ("d".to_string(), String::new()),
                ("e".to_string(), "a=b".to_string()),
                ("empty".to_string(), String::new()),
                (String::new(), "v".to_string()),
            ]
        );
        assert!(query_pairs("").is_empty());

        let url = Url::parse("https://example.com/search?q=rust+browser&page=2&x=%2F").unwrap();
        assert_eq!(
            url.query_pairs(),
            vec![
                ("q".to_string(), "rust browser".to_string()),
                ("page".to_string(), "2".to_string()),
                ("x".to_string(), "/".to_string()),
            ]
        );
        assert!(Url::parse("https://example.com/").unwrap().query_pairs().is_empty());
    }

    #[test]
    fn ipv6_hosts_are_canonicalized_and_lowercased() {
        let url = Url::parse("http://[2001:0DB8:0:0:0:0:0:0001]:8080/x").unwrap();
        assert_eq!(url.host, "[2001:db8::1]");
        assert_eq!(url.port, Some(8080));
        assert_eq!(url.to_string(), "http://[2001:db8::1]:8080/x");
        assert_eq!(url.host_header(), "[2001:db8::1]:8080");

        let url = Url::parse("https://[::FFFF:127.0.0.1]:443/").unwrap();
        assert_eq!(url.host, "[::ffff:127.0.0.1]");
        assert_eq!(url.to_string(), "https://[::ffff:127.0.0.1]/");

        assert_eq!(
            Url::parse("http://[not-an-ip]/"),
            Err(UrlError::InvalidHost)
        );
        assert_eq!(
            Url::parse("http://[::1/"),
            Err(UrlError::InvalidHost)
        );
        assert_eq!(
            Url::parse("http://[::1]suffix/"),
            Err(UrlError::InvalidPort)
        );
    }

    #[test]
    fn default_ports_for_all_special_schemes() {
        let ws = Url::parse("ws://Example.com:80/chat").unwrap();
        assert_eq!(ws.effective_port(), Some(80));
        assert_eq!(ws.to_string(), "ws://example.com/chat");
        assert_eq!(ws.host_header(), "example.com");

        let wss = Url::parse("wss://example.com:443/chat").unwrap();
        assert_eq!(wss.effective_port(), Some(443));
        assert_eq!(wss.to_string(), "wss://example.com/chat");

        let ftp = Url::parse("ftp://example.com:21/pub").unwrap();
        assert_eq!(ftp.effective_port(), Some(21));
        assert_eq!(ftp.to_string(), "ftp://example.com/pub");

        let nondefault = Url::parse("ws://example.com:443/chat").unwrap();
        assert_eq!(nondefault.to_string(), "ws://example.com:443/chat");
        assert_eq!(nondefault.host_header(), "example.com:443");

        let plain = Url::parse("http://example.com/").unwrap();
        assert_eq!(plain.effective_port(), Some(80));
        let file = Url::parse("file:///tmp/x").unwrap();
        assert_eq!(file.effective_port(), None);
    }

    #[test]
    fn userinfo_percent_encodes_unsafe_characters() {
        let url = Url::parse("http://us|er:p?w@example.com/").unwrap_err();
        // '?' ends the authority, so the '@' is part of the path/authority error.
        assert!(matches!(url, UrlError::InvalidHost | UrlError::InvalidPort));

        let url = Url::parse("http://us|er:p@ss@example.com/").unwrap();
        assert_eq!(url.username, "us%7Cer");
        assert_eq!(url.password.as_deref(), Some("p%40ss"));
        assert_eq!(url.host, "example.com");
        assert_eq!(url.to_string(), "http://us%7Cer:p%40ss@example.com/");

        let url = Url::parse("http://a%20b:secret@example.com/x").unwrap();
        assert_eq!(url.username, "a%20b");
        assert_eq!(url.password.as_deref(), Some("secret"));
        assert_eq!(url.to_string(), "http://a%20b:secret@example.com/x");
    }

    #[test]
    fn repeated_slashes_survive_and_dot_segments_collapse() {
        assert_eq!(
            Url::parse("https://example.com/a//b/./c/../d").unwrap().path,
            "/a//b/d"
        );
        assert_eq!(
            Url::parse("https://example.com/a//b").unwrap().path,
            "/a//b"
        );
        assert_eq!(Url::parse("https://example.com/.").unwrap().path, "/");
        assert_eq!(Url::parse("https://example.com/..").unwrap().path, "/");
        assert_eq!(Url::parse("https://example.com/../a").unwrap().path, "/a");
        assert_eq!(
            Url::parse("https://example.com/a/b/..").unwrap().path,
            "/a/"
        );
        assert_eq!(
            Url::parse("https://example.com/a/b/.").unwrap().path,
            "/a/b/"
        );
        assert_eq!(
            Url::parse("https://example.com/a/b/../../c").unwrap().path,
            "/c"
        );
        assert_eq!(
            Url::parse("https://example.com/a/./b/%2e%2e/c").unwrap().path,
            "/a/c"
        );
    }

    #[test]
    fn file_urls_parse_and_display() {
        let url = Url::parse("file:///home/user/index.html").unwrap();
        assert_eq!(url.scheme, "file");
        assert_eq!(url.host, "");
        assert!(url.has_authority);
        assert_eq!(url.path, "/home/user/index.html");
        assert_eq!(url.to_string(), "file:///home/user/index.html");

        let url = Url::parse("file://localhost/tmp/a.txt").unwrap();
        assert_eq!(url.host, "localhost");
        assert_eq!(url.path, "/tmp/a.txt");
        assert_eq!(url.to_string(), "file://localhost/tmp/a.txt");

        let url = Url::parse("file:/tmp/a.txt").unwrap();
        assert_eq!(url.host, "");
        assert_eq!(url.to_string(), "file:///tmp/a.txt");

        let url = Url::parse("file:relative.txt").unwrap();
        assert_eq!(url.host, "");
        assert_eq!(url.path, "/relative.txt");
        assert_eq!(url.to_string(), "file:///relative.txt");

        let url = Url::parse("file:///C:/Users/me/file.txt").unwrap();
        assert_eq!(url.path, "/C:/Users/me/file.txt");
        assert_eq!(url.to_string(), "file:///C:/Users/me/file.txt");

        let base = Url::parse("file:///home/user/page.html").unwrap();
        assert_eq!(
            base.join("other.html").unwrap().to_string(),
            "file:///home/user/other.html"
        );
        assert_eq!(
            base.join("../top.html").unwrap().to_string(),
            "file:///home/top.html"
        );
    }

    #[test]
    fn data_and_blob_urls_parse_as_opaque_paths() {
        let data = Url::parse("data:text/html,<h1>Hi</h1>").unwrap();
        assert_eq!(data.scheme, "data");
        assert!(!data.has_authority);
        assert_eq!(data.host, "");
        assert_eq!(data.path, "text/html,<h1>Hi</h1>");
        assert_eq!(data.to_string(), "data:text/html,<h1>Hi</h1>");

        let spaced = Url::parse("data:text/plain,hello world").unwrap();
        assert_eq!(spaced.path, "text/plain,hello%20world");
        assert_eq!(spaced.to_string(), "data:text/plain,hello%20world");

        let blob = Url::parse("blob:https://example.com/550e8400-e29b-41d4-a716#frag").unwrap();
        assert_eq!(blob.scheme, "blob");
        assert!(!blob.has_authority);
        assert_eq!(blob.path, "https://example.com/550e8400-e29b-41d4-a716");
        assert_eq!(blob.fragment.as_deref(), Some("frag"));
        assert_eq!(
            blob.to_string(),
            "blob:https://example.com/550e8400-e29b-41d4-a716#frag"
        );
    }

    #[test]
    fn join_empty_reference_drops_fragment_and_keeps_query() {
        let base = Url::parse("https://example.com/a/b/page?x=1#old").unwrap();
        assert_eq!(base.join("").unwrap().to_string(), "https://example.com/a/b/page?x=1");
        assert_eq!(base.join("?").unwrap().to_string(), "https://example.com/a/b/page?");
        assert_eq!(
            base.join("#").unwrap().to_string(),
            "https://example.com/a/b/page?x=1#"
        );
        assert_eq!(
            base.join("?y=2").unwrap().to_string(),
            "https://example.com/a/b/page?y=2"
        );
        assert_eq!(
            base.join("#new").unwrap().to_string(),
            "https://example.com/a/b/page?x=1#new"
        );
        assert_eq!(
            base.join("?y=2#new").unwrap().to_string(),
            "https://example.com/a/b/page?y=2#new"
        );
    }

    #[test]
    fn join_dot_references_and_directory_edges() {
        let base = Url::parse("https://example.com/a/b/page").unwrap();
        assert_eq!(base.join(".").unwrap().to_string(), "https://example.com/a/b/");
        assert_eq!(base.join("..").unwrap().to_string(), "https://example.com/a/");
        assert_eq!(
            base.join("../..").unwrap().to_string(),
            "https://example.com/"
        );
        assert_eq!(
            base.join("../../../../x").unwrap().to_string(),
            "https://example.com/x"
        );
        assert_eq!(
            base.join("../").unwrap().to_string(),
            "https://example.com/a/"
        );
        assert_eq!(
            base.join("./").unwrap().to_string(),
            "https://example.com/a/b/"
        );
        assert_eq!(
            base.join("/root/../final").unwrap().to_string(),
            "https://example.com/final"
        );
    }

    #[test]
    fn join_protocol_relative_absolute_and_backslash_refs() {
        let base = Url::parse("http://example.com/a/b/page").unwrap();
        assert_eq!(
            base.join("//other.net:80/x").unwrap().to_string(),
            "http://other.net/x"
        );
        assert_eq!(
            base.join("//other.net:443/x").unwrap().to_string(),
            "http://other.net:443/x"
        );
        assert_eq!(
            base.join("https://other.net/y").unwrap().to_string(),
            "https://other.net/y"
        );
        assert_eq!(
            base.join(r"\\other.net\x").unwrap().to_string(),
            "http://other.net/x"
        );
        assert_eq!(
            base.join(r"..\c").unwrap().to_string(),
            "http://example.com/a/c"
        );
        assert_eq!(
            base.join("http:relative").unwrap().to_string(),
            "http://relative/"
        );
    }

    #[test]
    fn absolute_and_relative_join_encodes_and_preserves_fragments() {
        let base = Url::parse("https://example.com/dir/page?old=1#frag").unwrap();
        let joined = base.join("a b?q=ü&x=1#f g").unwrap();
        assert_eq!(joined.path, "/dir/a%20b");
        assert_eq!(joined.query.as_deref(), Some("q=%C3%BC&x=1"));
        assert_eq!(joined.fragment.as_deref(), Some("f%20g"));
        assert_eq!(
            joined.to_string(),
            "https://example.com/dir/a%20b?q=%C3%BC&x=1#f%20g"
        );

        let reparsed = Url::parse(&joined.to_string()).unwrap();
        assert_eq!(reparsed, joined);
    }

    #[test]
    fn scheme_and_host_case_normalization() {
        let url = Url::parse("HTTPS://EXAMPLE.COM:443/Mixed/Case?A=B#Frag").unwrap();
        assert_eq!(url.scheme, "https");
        assert_eq!(url.host, "example.com");
        assert_eq!(url.port, Some(443));
        assert_eq!(url.path, "/Mixed/Case");
        assert_eq!(url.query.as_deref(), Some("A=B"));
        assert_eq!(url.fragment.as_deref(), Some("Frag"));
        assert_eq!(url.to_string(), "https://example.com/Mixed/Case?A=B#Frag");

        let mixed = Url::parse("HtTp://LocalHost:8080/").unwrap();
        assert_eq!(mixed.scheme, "http");
        assert_eq!(mixed.host, "localhost");
        assert_eq!(mixed.to_string(), "http://localhost:8080/");
    }

    #[test]
    fn invalid_ports_and_ipv6_forms_are_rejected() {
        assert_eq!(
            Url::parse("http://example.com:abc/"),
            Err(UrlError::InvalidPort)
        );
        assert_eq!(
            Url::parse("http://example.com:65536/"),
            Err(UrlError::InvalidPort)
        );
        assert_eq!(
            Url::parse("http://[::1"),
            Err(UrlError::InvalidHost)
        );
        assert_eq!(
            Url::parse("http://[::1]extra/"),
            Err(UrlError::InvalidPort)
        );
        // Default-port elision only happens for matching scheme.
        assert_eq!(
            Url::parse("ftp://example.com:443/").unwrap().to_string(),
            "ftp://example.com:443/"
        );
    }

    #[test]
    fn query_and_fragment_preserved_without_double_encoding() {
        let url =
            Url::parse("https://example.com/p?x=a%20b&y=c+d&z=%2F#f%20g?h=1#2").unwrap();
        assert_eq!(url.query.as_deref(), Some("x=a%20b&y=c+d&z=%2F"));
        assert_eq!(url.fragment.as_deref(), Some("f%20g?h=1#2"));
        assert_eq!(
            url.to_string(),
            "https://example.com/p?x=a%20b&y=c+d&z=%2F#f%20g?h=1#2"
        );
        assert_eq!(
            url.request_target(),
            "/p?x=a%20b&y=c+d&z=%2F"
        );

        // Non-special queries do not percent-encode apostrophes.
        let non_special = Url::parse("custom://host/p?q=it's").unwrap();
        assert_eq!(non_special.query.as_deref(), Some("q=it's"));
    }
}
