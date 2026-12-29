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
    /// True for non-special schemes whose path is opaque (cannot be a base).
    pub opaque_path: bool,
}

impl Url {
    pub fn parse(input: &str) -> Result<Self, UrlError> {
        parse_url(input, None)
    }

    pub fn is_default_port(&self) -> bool {
        is_default_port(&self.scheme, self.port)
    }

    pub fn effective_port(&self) -> Option<u16> {
        self.port.or(default_port(&self.scheme))
    }

    pub fn port_string(&self) -> String {
        match self.port {
            Some(p) if !self.is_default_port() => p.to_string(),
            _ => String::new(),
        }
    }

    pub fn serialized_host(&self) -> String {
        let port = self.port_string();
        if port.is_empty() {
            self.host.clone()
        } else {
            format!("{}:{}", self.host, port)
        }
    }

    /// Serialized pathname (same as the WHATWG `pathname` getter).
    pub fn pathname(&self) -> String {
        self.path.clone()
    }

    pub fn origin(&self) -> Option<String> {
        match self.scheme.as_str() {
            "http" | "https" | "ws" | "wss" | "ftp" => {
                if self.host.is_empty() {
                    None
                } else {
                    Some(format!("{}://{}", self.scheme, self.serialized_host()))
                }
            }
            "blob" => {
                let inner = Url::parse(&self.path).ok()?;
                if matches!(inner.scheme.as_str(), "http" | "https") {
                    inner.origin()
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    pub fn query_pairs(&self) -> Vec<(String, String)> {
        match &self.query {
            Some(q) => query_pairs(q),
            None => Vec::new(),
        }
    }

    /// Value for the HTTP `Host` header.
    pub fn host_header(&self) -> String {
        self.serialized_host()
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
        parse_url(reference, Some(self))
    }

    /// WHATWG URL component setters (used by the JS prelude).
    pub fn set_component(&mut self, component: &str, value: &str) {
        match component {
            "protocol" => self.set_protocol(value),
            "username" => self.set_username(value),
            "password" => self.set_password(value),
            "host" => self.set_host(value),
            "hostname" => self.set_hostname(value),
            "port" => self.set_port(value),
            "pathname" => self.set_pathname(value),
            "search" => self.set_search(value),
            "hash" => self.set_hash(value),
            _ => {}
        }
    }

    fn can_have_credentials(&self) -> bool {
        self.has_authority && !self.host.is_empty() && self.scheme != "file"
    }

    fn set_protocol(&mut self, value: &str) {
        let value = remove_tabs_newlines(value);
        let mut input = value;
        if !input.ends_with(':') {
            input.push(':');
        }
        let Some(colon) = input.find(':') else { return };
        let scheme = &input[..colon];
        if scheme.is_empty() || !is_valid_scheme(scheme) {
            return;
        }
        // Anything after the colon must not be present in the state-override
        // scheme parse (the colon terminates it).
        let scheme = scheme.to_ascii_lowercase();
        if scheme == self.scheme {
            return;
        }
        let old_special = is_special_scheme(&self.scheme);
        let new_special = is_special_scheme(&scheme);
        if old_special != new_special {
            return;
        }
        let has_credentials = !self.username.is_empty()
            || self.password.as_deref().is_some_and(|p| !p.is_empty());
        if scheme == "file" {
            if has_credentials || self.port.is_some() || self.host.is_empty() {
                return;
            }
        } else if self.scheme == "file" && self.host.is_empty() {
            return;
        }
        self.scheme = scheme;
        if self.port == default_port(&self.scheme) {
            self.port = None;
        }
        self.sync_opaque_flag();
    }

    fn set_username(&mut self, value: &str) {
        if !self.can_have_credentials() {
            return;
        }
        self.username = encode_str(value, EncodeSet::Userinfo);
    }

    fn set_password(&mut self, value: &str) {
        if !self.can_have_credentials() {
            return;
        }
        let encoded = encode_str(value, EncodeSet::Userinfo);
        self.password = if encoded.is_empty() {
            None
        } else {
            Some(encoded)
        };
    }

    fn set_host(&mut self, value: &str) {
        if self.opaque_path {
            return;
        }
        let value = remove_tabs_newlines(value);
        let special = is_special_scheme(&self.scheme);
        let cut = value
            .find(|c| matches!(c, '/' | '?' | '#') || (special && c == '\\'))
            .unwrap_or(value.len());
        let value = &value[..cut];
        if self.scheme == "file" {
            if has_port_colon(value) || value.contains('@') {
                return;
            }
            let host = if value.is_empty() {
                String::new()
            } else {
                let Ok(host) = parse_host(value, true, true) else {
                    return;
                };
                normalize_localhost_if_file(host, "file")
            };
            self.host = host;
            self.port = None;
            self.has_authority = true;
            return;
        }
        if !special && value.starts_with(':') {
            return;
        }
        let Some((host_raw, port_raw)) = split_host_port(value) else {
            return;
        };
        let Ok(host) = parse_host(host_raw, special, false) else {
            return;
        };
        if host.is_empty() {
            if special {
                return;
            }
            let has_creds = !self.username.is_empty()
                || self.password.as_deref().is_some_and(|p| !p.is_empty());
            if has_creds || self.port.is_some() {
                return;
            }
        }
        let port = match port_raw {
            None | Some("") => self.port,
            Some(p) => {
                let digits: String = p.chars().take_while(|c| c.is_ascii_digit()).collect();
                if digits.is_empty() {
                    self.port
                } else if let Ok(v) = digits.parse::<u32>() {
                    if v <= 65535 {
                        let port = v as u16;
                        if default_port(&self.scheme) == Some(port) {
                            None
                        } else {
                            Some(port)
                        }
                    } else {
                        self.port
                    }
                } else {
                    self.port
                }
            }
        };
        self.host = host;
        self.has_authority = true;
        self.port = port;
    }

    fn set_hostname(&mut self, value: &str) {
        if self.opaque_path {
            return;
        }
        let value = remove_tabs_newlines(value);
        let special = is_special_scheme(&self.scheme);
        let cut = value
            .find(|c| matches!(c, '/' | '?' | '#') || (special && c == '\\'))
            .unwrap_or(value.len());
        let value = &value[..cut];
        if self.scheme == "file" {
            if has_port_colon(value) || value.contains('@') {
                return;
            }
            let host = if value.is_empty() {
                String::new()
            } else {
                let Ok(host) = parse_host(value, true, true) else {
                    return;
                };
                normalize_localhost_if_file(host, "file")
            };
            self.host = host;
            self.port = None;
            self.has_authority = true;
            return;
        }
        if has_port_colon(value) {
            return;
        }
        let Ok(host) = parse_host(value, special, false) else {
            return;
        };
        if host.is_empty() {
            if special {
                return;
            }
            let has_creds = !self.username.is_empty()
                || self.password.as_deref().is_some_and(|p| !p.is_empty());
            if has_creds || self.port.is_some() {
                return;
            }
        }
        self.host = host;
        self.has_authority = true;
    }

    fn set_port(&mut self, value: &str) {
        if self.opaque_path || !self.has_authority || self.host.is_empty() || self.scheme == "file" {
            return;
        }
        if value.is_empty() {
            self.port = None;
            return;
        }
        let value = remove_tabs_newlines(value);
        if value.is_empty() {
            return;
        }
        let digits: String = value.chars().take_while(|c| c.is_ascii_digit()).collect();
        if digits.is_empty() {
            return;
        }
        let Ok(port) = digits.parse::<u32>() else { return };
        if port > 65535 {
            return;
        }
        let port = port as u16;
        self.port = if default_port(&self.scheme) == Some(port) {
            None
        } else {
            Some(port)
        };
    }

    fn set_pathname(&mut self, value: &str) {
        if self.opaque_path {
            return;
        }
        let value = remove_tabs_newlines(value);
        let special = is_special_scheme(&self.scheme);
        if value.is_empty() {
            if special {
                self.path = "/".to_string();
            } else if self.has_authority {
                self.path = String::new();
            } else if self.path.starts_with('/') {
                self.path = "/".to_string();
            }
            return;
        }
        let mut raw = if special {
            value.replace('\\', "/")
        } else {
            value
        };
        if !raw.starts_with('/') {
            raw.insert(0, '/');
        }
        let normalized = normalize_path(&raw);
        self.path = encode_str(&normalized, EncodeSet::Path);
    }

    fn set_search(&mut self, value: &str) {
        let value = remove_tabs_newlines(value);
        if value.is_empty() {
            self.query = None;
            return;
        }
        let q = value.strip_prefix('?').unwrap_or(&value);
        let special = is_special_scheme(&self.scheme);
        self.query = Some(encode_str(
            q,
            if special { EncodeSet::SpecialQuery } else { EncodeSet::Query },
        ));
    }

    fn set_hash(&mut self, value: &str) {
        let value = remove_tabs_newlines(value);
        if value.is_empty() {
            self.fragment = None;
            return;
        }
        let f = value.strip_prefix('#').unwrap_or(&value);
        if f.is_empty() {
            self.fragment = Some(String::new());
        } else {
            self.fragment = Some(encode_str(f, EncodeSet::Fragment));
        }
    }

    fn sync_opaque_flag(&mut self) {
        let special = is_special_scheme(&self.scheme);
        self.opaque_path = !special && !self.has_authority && !self.path.starts_with('/');
    }
}

impl fmt::Display for Url {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:", self.scheme)?;
        if self.has_authority {
            write!(f, "//")?;
            let has_pass = self.password.as_deref().is_some_and(|p| !p.is_empty());
            if !self.username.is_empty() || has_pass {
                write!(f, "{}", self.username)?;
                if has_pass {
                    if let Some(password) = &self.password {
                        write!(f, ":{password}")?;
                    }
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
        } else if !self.opaque_path && self.path.starts_with("//") {
            // Avoid serializing a hostless path as a network-path reference.
            write!(f, "/.{}", self.path)?;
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


#[derive(Clone, Copy)]
enum EncodeSet {
    C0,
    Fragment,
    Query,
    SpecialQuery,
    Path,
    Userinfo,
    Opaque,
}

fn encode_str(input: &str, set: EncodeSet) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(input.len());
    for &byte in input.as_bytes() {
        let encode = match set {
            EncodeSet::C0 => byte <= 0x1F || byte > 0x7E,
            EncodeSet::Fragment => {
                byte <= 0x1F
                    || byte > 0x7E
                    || matches!(byte, b' ' | b'"' | b'<' | b'>' | b'`')
            }
            EncodeSet::Query => {
                byte <= 0x1F
                    || byte > 0x7E
                    || matches!(byte, b' ' | b'"' | b'#' | b'<' | b'>')
            }
            EncodeSet::SpecialQuery => {
                byte <= 0x1F
                    || byte > 0x7E
                    || matches!(byte, b' ' | b'"' | b'#' | b'<' | b'>' | b'\'')
            }
            EncodeSet::Path => {
                byte <= 0x1F
                    || byte > 0x7E
                    || matches!(
                        byte,
                        b' ' | b'"' | b'#' | b'<' | b'>' | b'?' | b'^' | b'`' | b'{' | b'}'
                    )
            }
            EncodeSet::Userinfo => {
                byte <= 0x1F
                    || byte > 0x7E
                    || matches!(
                        byte,
                        b' '
                            | b'"'
                            | b'#'
                            | b'<'
                            | b'>'
                            | b'?'
                            | b'^'
                            | b'`'
                            | b'{'
                            | b'}'
                            | b'/'
                            | b':'
                            | b';'
                            | b'='
                            | b'@'
                            | b'['
                            | b'\\'
                            | b']'
                            | b'|'
                    )
            }
            EncodeSet::Opaque => byte <= 0x1F || byte > 0x7E,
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

fn is_special_scheme(scheme: &str) -> bool {
    matches!(scheme, "http" | "https" | "ws" | "wss" | "ftp" | "file")
}

fn default_port(scheme: &str) -> Option<u16> {
    match scheme {
        "http" | "ws" => Some(80),
        "https" | "wss" => Some(443),
        "ftp" => Some(21),
        _ => None,
    }
}

fn is_default_port(scheme: &str, port: Option<u16>) -> bool {
    matches!(port, Some(p) if default_port(scheme) == Some(p))
}

fn remove_tabs_newlines(input: &str) -> String {
    input
        .chars()
        .filter(|&c| c != '\t' && c != '\n' && c != '\r')
        .collect()
}

fn preprocess_input(input: &str, trim_edges: bool) -> String {
    let mut s = input;
    if trim_edges {
        s = s.trim_matches(|c: char| (c as u32) <= 0x20);
    }
    remove_tabs_newlines(s)
}

fn scan_scheme(input: &str) -> Option<(String, usize)> {
    let mut chars = input.char_indices();
    let (_, first) = chars.next()?;
    if !first.is_ascii_alphabetic() {
        return None;
    }
    for (idx, c) in chars {
        if c == ':' {
            return Some((input[..idx].to_ascii_lowercase(), idx + 1));
        }
        if !(c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')) {
            return None;
        }
    }
    None
}

fn parse_url(raw: &str, base: Option<&Url>) -> Result<Url, UrlError> {
    let trimmed = raw.trim_matches(|c: char| (c as u32) <= 0x20);
    if trimmed.is_empty() {
        if let Some(base) = base {
            if base.opaque_path {
                return Err(UrlError::InvalidUrl);
            }
            let mut u = base.clone();
            u.fragment = None;
            return Ok(u);
        }
        return Err(UrlError::Empty);
    }
    let input = preprocess_input(raw, true);
    if let Some((scheme, rest_idx)) = scan_scheme(&input) {
        let rest = &input[rest_idx..];
        if let Some(base) = base {
            if base.scheme == scheme && is_special_scheme(&scheme) {
                return parse_relative(rest, base, true);
            }
        }
        return parse_absolute(&scheme, rest);
    }
    // No scheme.
    if let Some(base) = base {
        return parse_relative(&input, base, false);
    }
    // Preserve the historical error distinctions for the address bar / tests.
    if input.contains(':') {
        Err(UrlError::InvalidScheme)
    } else {
        Err(UrlError::MissingScheme)
    }
}

fn parse_relative(rest: &str, base: &Url, _scheme_equal: bool) -> Result<Url, UrlError> {
    let special = is_special_scheme(&base.scheme);
    if base.scheme == "file" {
        return parse_file(rest, Some(base));
    }
    if base.opaque_path {
        if let Some(frag) = rest.strip_prefix('#') {
            let mut u = base.clone();
            u.fragment = Some(encode_str(
                &remove_tabs_newlines(frag),
                EncodeSet::Fragment,
            ));
            return Ok(u);
        }
        return Err(UrlError::InvalidUrl);
    }
    if rest.is_empty() {
        let mut u = base.clone();
        u.fragment = None;
        return Ok(u);
    }
    if let Some(frag) = rest.strip_prefix('#') {
        let mut u = base.clone();
        u.fragment = Some(encode_str(
            &remove_tabs_newlines(frag),
            EncodeSet::Fragment,
        ));
        return Ok(u);
    }
    if let Some(q) = rest.strip_prefix('?') {
        let (q, frag) = split_hash(q);
        let mut u = base.clone();
        u.query = Some(encode_str(
            &remove_tabs_newlines(q),
            if special {
                EncodeSet::SpecialQuery
            } else {
                EncodeSet::Query
            },
        ));
        u.fragment = frag.map(|f| encode_str(&remove_tabs_newlines(f), EncodeSet::Fragment));
        return Ok(u);
    }

    // Network-path reference (//host/path, or backslash variants for special).
    let network_path = rest.starts_with("//")
        || (special && rest.starts_with("\\\\"))
        || (special
            && rest.len() >= 2
            && matches!(rest.as_bytes()[0], b'/' | b'\\')
            && matches!(rest.as_bytes()[1], b'/' | b'\\'));
    if network_path {
        let after = &rest[2..];
        let after = if special {
            after.trim_start_matches(|c| c == '/' || c == '\\')
        } else {
            after
        };
        return parse_authority_and_tail(&base.scheme, after, "", &None);
    }

    let (before_frag, fragment) = split_hash(rest);
    let (ref_path, ref_query) = split_query(before_frag);
    let ref_path = remove_tabs_newlines(ref_path);
    let ref_query = ref_query.map(|q| remove_tabs_newlines(&q));
    let fragment = fragment.map(|f| remove_tabs_newlines(&f));

    let (path_raw, query) = if ref_path.is_empty() {
        let query = match ref_query {
            Some(q) => Some(q),
            None => base.query.clone(),
        };
        (base.path.clone(), query)
    } else if ref_path.starts_with('/') || (special && ref_path.starts_with('\\')) {
        let p = if special {
            ref_path.replace('\\', "/")
        } else {
            ref_path
        };
        (normalize_path(&p), ref_query)
    } else {
        let rel = if special {
            ref_path.replace('\\', "/")
        } else {
            ref_path
        };
        let dir = match base.path.rfind('/') {
            Some(idx) => &base.path[..=idx],
            None => "/",
        };
        (normalize_path(&format!("{dir}{rel}")), ref_query)
    };
    let path = encode_str(&path_raw, EncodeSet::Path);
    let query = query.map(|q| {
        encode_str(
            &q,
            if special {
                EncodeSet::SpecialQuery
            } else {
                EncodeSet::Query
            },
        )
    });
    let fragment = fragment.map(|f| encode_str(&f, EncodeSet::Fragment));
    let mut u = base.clone();
    u.path = path;
    u.query = query;
    u.fragment = fragment;
    Ok(u)
}

fn parse_absolute(scheme: &str, rest: &str) -> Result<Url, UrlError> {
    match scheme {
        "file" => parse_file(rest, None),
        s if is_special_scheme(s) => parse_special_absolute(s, rest),
        s => parse_non_special(s, rest),
    }
}

fn parse_special_absolute(scheme: &str, rest: &str) -> Result<Url, UrlError> {
    // Special authority slashes/ignore-slashes: skip any leading '/' or '\'.
    let trimmed = rest.trim_start_matches(|c| c == '/' || c == '\\');
    parse_authority_and_tail(scheme, trimmed, "", &None)
}

fn parse_authority_and_tail(
    scheme: &str,
    after_slashes: &str,
    default_user: &str,
    default_pass: &Option<String>,
) -> Result<Url, UrlError> {
    let special = is_special_scheme(scheme);
    let cut = after_slashes
        .find(|c| matches!(c, '/' | '?' | '#') || (special && c == '\\'))
        .unwrap_or(after_slashes.len());
    let authority = &after_slashes[..cut];
    let tail = &after_slashes[cut..];
    let (username, password, host, port) = parse_authority(authority, scheme)?;
    let (path_raw, query, fragment) = parse_tail_parts(tail, special);
    let mut path = if path_raw.is_empty() {
        if special {
            "/".to_string()
        } else {
            String::new()
        }
    } else if path_raw.starts_with('/') {
        normalize_path(&path_raw)
    } else {
        normalize_path(&format!("/{path_raw}"))
    };
    if path.is_empty() && (scheme == "foren" || scheme == "about") {
        path = "/".to_string();
    }
    let path = encode_str(&path, EncodeSet::Path);
    let (username, password) = if username.is_empty() && password.is_none() {
        (default_user.to_string(), default_pass.clone())
    } else {
        (username, password)
    };
    let query = query.map(|q| {
        encode_str(
            &q,
            if special {
                EncodeSet::SpecialQuery
            } else {
                EncodeSet::Query
            },
        )
    });
    let fragment = fragment.map(|f| encode_str(&f, EncodeSet::Fragment));
    Ok(Url {
        scheme: scheme.to_string(),
        host,
        port,
        path,
        query,
        fragment,
        has_authority: true,
        username,
        password,
        opaque_path: false,
    })
}

fn parse_non_special(scheme: &str, rest: &str) -> Result<Url, UrlError> {
    if let Some(after) = rest.strip_prefix("//") {
        return parse_authority_and_tail(scheme, after, "", &None);
    }
    if rest.starts_with('/') {
        let (path_raw, query, fragment) = parse_tail_parts(rest, false);
        let path = encode_str(&normalize_path(&path_raw), EncodeSet::Path);
        let query = query.map(|q| encode_str(&q, EncodeSet::Query));
        let fragment = fragment.map(|f| encode_str(&f, EncodeSet::Fragment));
        return Ok(Url {
            scheme: scheme.to_string(),
            host: String::new(),
            port: None,
            path,
            query,
            fragment,
            has_authority: false,
            username: String::new(),
            password: None,
            opaque_path: false,
        });
    }
    // Opaque path.
    let (before_frag, fragment) = split_hash(rest);
    let (before_query, query) = split_query(before_frag);
    let mut opaque = remove_tabs_newlines(before_query);
    if query.is_some() || fragment.is_some() {
        if opaque.ends_with(' ') {
            opaque.pop();
            opaque.push_str("%20");
        }
    }
    let path = encode_str(&opaque, EncodeSet::Opaque);
    let query = query.map(|q| encode_str(&remove_tabs_newlines(&q), EncodeSet::Query));
    let fragment = fragment.map(|f| encode_str(&remove_tabs_newlines(&f), EncodeSet::Fragment));
    Ok(Url {
        scheme: scheme.to_string(),
        host: String::new(),
        port: None,
        path,
        query,
        fragment,
        has_authority: false,
        username: String::new(),
        password: None,
        opaque_path: true,
    })
}

fn parse_file(rest: &str, base: Option<&Url>) -> Result<Url, UrlError> {
    let bytes = rest.as_bytes();
    let two_slashes = bytes.len() >= 2
        && matches!(bytes[0], b'/' | b'\\')
        && matches!(bytes[1], b'/' | b'\\');
    if two_slashes {
        return parse_file_authority(rest, base);
    }
    let base_file = base.filter(|b| b.scheme == "file");
    if let Some(base) = base_file {
        if rest.is_empty() {
            let mut u = base.clone();
            u.fragment = None;
            return Ok(u);
        }
        if let Some(frag) = rest.strip_prefix('#') {
            let mut u = base.clone();
            u.fragment = Some(encode_str(
                &remove_tabs_newlines(frag),
                EncodeSet::Fragment,
            ));
            return Ok(u);
        }
        if let Some(q) = rest.strip_prefix('?') {
            let (q, frag) = split_hash(q);
            let mut u = base.clone();
            u.query = Some(encode_str(
                &remove_tabs_newlines(q),
                EncodeSet::SpecialQuery,
            ));
            u.fragment = frag.map(|f| encode_str(&remove_tabs_newlines(f), EncodeSet::Fragment));
            return Ok(u);
        }
    }
    let host_from_base = base_file.map(|b| b.host.clone()).unwrap_or_default();
    let base_dir = base_file.map(|b| b.path.clone()).unwrap_or_default();
    let base_drive = file_drive_prefix(&base_dir);
    if let Some(after) = rest.strip_prefix('/').or_else(|| rest.strip_prefix('\\')) {
        let (path_raw, query, fragment) = parse_tail_parts(after, true);
        let mut raw_path = format!("/{path_raw}");
        if let Some(drive) = &base_drive {
            if !path_starts_with_drive(&raw_path) {
                raw_path = format!("{drive}{raw_path}");
            }
        }
        let combined = normalize_file_path(&raw_path);
        return build_file_url(host_from_base, combined, query, fragment);
    }
    let (path_raw, query, fragment) = parse_tail_parts(rest, true);
    if is_windows_drive_prefix(&path_raw) {
        let combined = normalize_file_path(&format!("/{path_raw}"));
        return build_file_url(host_from_base, combined, query, fragment);
    }
    let combined = if rest.is_empty() || rest.starts_with('?') || rest.starts_with('#') {
        let mut p = base_dir.clone();
        if p.is_empty() {
            p = "/".to_string();
        }
        normalize_file_path(&p)
    } else if base_file.is_some() {
        let dir = match base_dir.rfind('/') {
            Some(idx) => &base_dir[..=idx],
            None => "/",
        };
        normalize_file_path(&format!("{dir}{path_raw}"))
    } else {
        normalize_file_path(&format!("/{path_raw}"))
    };
    build_file_url(host_from_base, combined, query, fragment)
}

fn build_file_url(
    host: String,
    path: String,
    query: Option<String>,
    fragment: Option<String>,
) -> Result<Url, UrlError> {
    let query = query.map(|q| encode_str(&remove_tabs_newlines(&q), EncodeSet::SpecialQuery));
    let fragment = fragment.map(|f| encode_str(&remove_tabs_newlines(&f), EncodeSet::Fragment));
    Ok(Url {
        scheme: "file".to_string(),
        host,
        port: None,
        path: encode_str(&path, EncodeSet::Path),
        query,
        fragment,
        has_authority: true,
        username: String::new(),
        password: None,
        opaque_path: false,
    })
}

fn parse_file_authority(rest: &str, _base: Option<&Url>) -> Result<Url, UrlError> {
    let after = &rest[2..];
    let cut = after
        .find(|c| matches!(c, '/' | '\\' | '?' | '#'))
        .unwrap_or(after.len());
    let host_slice = &after[..cut];
    let tail = &after[cut..];
    let (path_raw, query, fragment) = parse_tail_parts(tail, true);
    // A Windows drive letter in the host position is parsed as a drive path
    // with an empty host (e.g. `file://C:/foo` -> `file:///C:/foo`).
    if is_windows_drive_prefix(host_slice) {
        let combined = normalize_file_path(&format!("/{host_slice}{path_raw}"));
        return build_file_url(String::new(), combined, query, fragment);
    }
    if host_slice.contains('@') {
        return Err(UrlError::InvalidHost);
    }
    if host_slice.contains(':') && !host_slice.starts_with('[') {
        return Err(UrlError::InvalidHost);
    }
    let host = if host_slice.is_empty() || host_slice.eq_ignore_ascii_case("localhost") {
        String::new()
    } else {
        let host = parse_host(host_slice, true, true)?;
        if host.eq_ignore_ascii_case("localhost") {
            String::new()
        } else {
            host
        }
    };
    let path = if path_raw.is_empty() {
        "/".to_string()
    } else if path_raw.starts_with('/') {
        normalize_file_path(&path_raw)
    } else {
        normalize_file_path(&format!("/{path_raw}"))
    };
    build_file_url(host, path, query, fragment)
}

fn is_drive_segment(seg: &str) -> bool {
    let b = seg.as_bytes();
    b.len() == 2 && b[0].is_ascii_alphabetic() && matches!(b[1], b':' | b'|')
}

fn file_drive_prefix(path: &str) -> Option<String> {
    if !path.starts_with('/') {
        return None;
    }
    let end = path[1..].find('/').map(|i| i + 1).unwrap_or(path.len());
    let seg = &path[1..end];
    if is_drive_segment(seg) {
        Some(format!("/{}:", seg.as_bytes()[0] as char))
    } else {
        None
    }
}

fn path_starts_with_drive(path: &str) -> bool {
    path.starts_with('/') && file_drive_prefix(path).is_some()
}

fn normalize_file_path(raw: &str) -> String {
    let mut path = raw.replace('\\', "/");
    if !path.starts_with('/') {
        path.insert(0, '/');
    }
    let normalized = normalize_path_file(&path);
    convert_drive_letter(&normalized).unwrap_or(normalized)
}

fn normalize_path_file(path: &str) -> String {
    if path.is_empty() || !path.starts_with('/') {
        return normalize_path(path);
    }
    let raw: Vec<&str> = path[1..].split('/').collect();
    let last_idx = raw.len() - 1;
    let mut segments: Vec<&str> = Vec::new();
    for (idx, segment) in raw.iter().enumerate() {
        let is_last = idx == last_idx;
        match dot_segment_kind(segment) {
            1 => {
                if is_last {
                    segments.push("");
                }
            }
            2 => {
                let at_drive_root =
                    segments.len() == 1 && is_drive_segment(segments[0]);
                if !segments.is_empty() && !at_drive_root {
                    segments.pop();
                }
                if is_last {
                    segments.push("");
                }
            }
            _ => segments.push(segment),
        }
    }
    let mut out = String::from("/");
    out.push_str(&segments.join("/"));
    out
}

fn convert_drive_letter(path: &str) -> Option<String> {
    let bytes = path.as_bytes();
    let seg_start = if path.starts_with('/') { 1 } else { 0 };
    if bytes.len() > seg_start + 1
        && bytes[seg_start].is_ascii_alphabetic()
        && bytes[seg_start + 1] == b'|'
        && (bytes.len() == seg_start + 2 || bytes[seg_start + 2] == b'/')
    {
        let mut out = path.to_string();
        out.replace_range(seg_start + 1..seg_start + 2, ":");
        return Some(out);
    }
    None
}

fn is_windows_drive_prefix(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 2
        && b[0].is_ascii_alphabetic()
        && matches!(b[1], b':' | b'|')
        && (b.len() == 2 || matches!(b[2], b'/' | b'\\'))
}

fn parse_tail_parts(
    tail: &str,
    special: bool,
) -> (String, Option<String>, Option<String>) {
    let (before_frag, fragment) = split_hash(tail);
    let (before_query, query) = split_query(before_frag);
    let mut path = remove_tabs_newlines(before_query);
    if special {
        path = path.replace('\\', "/");
    }
    let query = query.map(|q| remove_tabs_newlines(&q));
    let fragment = fragment.map(|f| remove_tabs_newlines(&f));
    (path, query, fragment)
}

fn split_hash(s: &str) -> (&str, Option<&str>) {
    match s.split_once('#') {
        Some((a, b)) => (a, Some(b)),
        None => (s, None),
    }
}

fn split_query(s: &str) -> (&str, Option<String>) {
    match s.split_once('?') {
        Some((a, b)) => (a, Some(b.to_string())),
        None => (s, None),
    }
}

fn parse_authority(
    authority: &str,
    scheme: &str,
) -> Result<(String, Option<String>, String, Option<u16>), UrlError> {
    let special = is_special_scheme(scheme);
    let (userinfo, hostport) = match authority.rsplit_once('@') {
        Some((userinfo, hostport)) => (Some(userinfo), hostport),
        None => (None, authority),
    };
    let (username, password) = match userinfo {
        Some(info) => match info.split_once(':') {
            Some((user, pass)) => (
                encode_str(user, EncodeSet::Userinfo),
                Some(encode_str(pass, EncodeSet::Userinfo)),
            ),
            None => (encode_str(info, EncodeSet::Userinfo), None),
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

    let host = if host_raw.is_empty() {
        if special && scheme != "file" {
            return Err(UrlError::InvalidHost);
        }
        if !special && (authority.contains('@') || port_str.is_some()) {
            return Err(UrlError::InvalidHost);
        }
        String::new()
    } else if scheme == "file" {
        parse_host(host_raw, true, true)?
    } else {
        parse_host(host_raw, special, false)?
    };

    let port = match port_str {
        None | Some("") => None,
        Some(p) => Some(parse_port_text(p, scheme)?),
    };
    Ok((username, password, host, port))
}

fn parse_port_text(p: &str, _scheme: &str) -> Result<u16, UrlError> {
    if p.is_empty() {
        return Err(UrlError::InvalidPort);
    }
    if !p.bytes().all(|b| b.is_ascii_digit()) {
        return Err(UrlError::InvalidPort);
    }
    let value = p.parse::<u64>().map_err(|_| UrlError::InvalidPort)?;
    if value > 65535 {
        return Err(UrlError::InvalidPort);
    }
    Ok(value as u16)
}

fn split_host_port(value: &str) -> Option<(&str, Option<&str>)> {
    if value.starts_with('[') {
        let end = value.find(']')?;
        let host = &value[..=end];
        let rest = &value[end + 1..];
        if rest.is_empty() {
            return Some((host, None));
        }
        if let Some(p) = rest.strip_prefix(':') {
            return Some((host, Some(p)));
        }
        return None;
    }
    match value.rsplit_once(':') {
        Some((h, p)) => Some((h, Some(p))),
        None => Some((value, None)),
    }
}

fn has_port_colon(value: &str) -> bool {
    if let Some(end) = value.find(']') {
        value[end + 1..].contains(':')
    } else {
        value.contains(':')
    }
}

fn normalize_localhost_if_file(host: String, scheme: &str) -> String {
    if scheme == "file" && host.eq_ignore_ascii_case("localhost") {
        String::new()
    } else {
        host
    }
}

fn parse_host(raw: &str, special: bool, _is_file: bool) -> Result<String, UrlError> {
    if raw.starts_with('[') {
        if !raw.ends_with(']') {
            return Err(UrlError::InvalidHost);
        }
        let inner = &raw[1..raw.len() - 1];
        let addr = inner
            .parse::<std::net::Ipv6Addr>()
            .map_err(|_| UrlError::InvalidHost)?;
        return Ok(format!("[{}]", addr));
    }
    if !special {
        return parse_opaque_host(raw);
    }
    let bytes = percent_decode(raw);
    let decoded = String::from_utf8(bytes).map_err(|_| UrlError::InvalidHost)?;
    let ascii = domain_to_ascii(&decoded)?;
    if ascii.is_empty() {
        return Err(UrlError::InvalidHost);
    }
    if ends_in_a_number(&ascii) {
        return parse_ipv4(&ascii);
    }
    // Forbidden domain code points.
    if ascii.chars().any(forbidden_domain_code_point) {
        return Err(UrlError::InvalidHost);
    }
    Ok(ascii)
}

fn parse_opaque_host(raw: &str) -> Result<String, UrlError> {
    if raw.chars().any(forbidden_host_code_point) {
        return Err(UrlError::InvalidHost);
    }
    Ok(encode_str(raw, EncodeSet::C0))
}

fn forbidden_host_code_point(c: char) -> bool {
    matches!(
        c,
        '\0' | '\t' | '\n' | '\r' | ' ' | '#' | '/' | ':' | '<' | '>' | '?' | '@' | '[' | '\\'
            | ']' | '^' | '|'
    )
}

fn forbidden_domain_code_point(c: char) -> bool {
    let cp = c as u32;
    cp <= 0x1F
        || c == ' '
        || c == 0x7F as char
        || matches!(c, '%' | '#' | '/' | ':' | '<' | '>' | '?' | '@' | '[' | '\\' | ']' | '^' | '|')
}

fn domain_to_ascii(domain: &str) -> Result<String, UrlError> {
    // Basic UTS46 mapping adequate for common IDNA cases.
    let mut mapped = String::new();
    for c in domain.chars() {
        let cp = c as u32;
        if matches!(c, '\u{200C}' | '\u{200D}') {
            return Err(UrlError::InvalidHost);
        }
        if c == '\u{FFFD}'
            || (0xFDD0..=0xFDEF).contains(&cp)
            || (cp & 0xFFFE) == 0xFFFE
            || matches!(c, '\u{00A0}' | '\u{3000}' | '\u{2000}'..='\u{200A}')
        {
            mapped.push(' ');
            continue;
        }
        match c {
            '\u{3002}' | '\u{FF0E}' | '\u{FF61}' => mapped.push('.'),
            '\u{00AD}' | '\u{200B}' | '\u{2060}' | '\u{FEFF}' => {}
            '\u{FF01}'..='\u{FF5E}' => {
                let ascii = char::from_u32(c as u32 - 0xFEE0).unwrap_or(c);
                mapped.push(ascii.to_ascii_lowercase());
            }
            '\u{1D400}'..='\u{1D6A3}' => {
                let off = (cp - 0x1D400) % 52;
                let ascii = if off < 26 { b'a' + off as u8 } else { b'A' + (off - 26) as u8 };
                mapped.push((ascii as char).to_ascii_lowercase());
            }
            '\u{1D7CE}'..='\u{1D7FF}' => {
                let off = (cp - 0x1D7CE) % 10;
                mapped.push((b'0' + off as u8) as char);
            }
            _ => {
                for lc in c.to_lowercase() {
                    mapped.push(lc);
                }
            }
        }
    }
    let mut labels = Vec::new();
    for label in mapped.split('.') {
        if label.is_empty() {
            labels.push(String::new());
            continue;
        }
        if label.starts_with("xn--") && !label.is_ascii() {
            return Err(UrlError::InvalidHost);
        }
        if label.is_ascii() {
            labels.push(label.to_string());
        } else {
            let mut encoded = punycode_encode(label).ok_or(UrlError::InvalidHost)?;
            encoded.insert_str(0, "xn--");
            labels.push(encoded);
        }
    }
    Ok(labels.join("."))
}

fn punycode_encode(input: &str) -> Option<String> {
    const BASE: u32 = 36;
    const TMIN: u32 = 1;
    const TMAX: u32 = 26;
    const SKEW: u32 = 38;
    const DAMP: u32 = 700;
    const INITIAL_BIAS: u32 = 72;
    const INITIAL_N: u32 = 128;
    fn adapt(mut delta: u32, numpoints: u32, firsttime: bool) -> u32 {
        delta = if firsttime { delta / DAMP } else { delta / 2 };
        delta += delta / numpoints;
        let mut k = 0;
        while delta > ((BASE - TMIN) * TMAX) / 2 {
            delta /= BASE - TMIN;
            k += BASE;
        }
        k + (((BASE - TMIN + 1) * delta) / (delta + SKEW))
    }
    fn digit(d: u32) -> char {
        if d < 26 {
            (b'a' + d as u8) as char
        } else {
            (b'0' + (d - 26) as u8) as char
        }
    }
    let chars: Vec<char> = input.chars().collect();
    let mut output: String = chars.iter().filter(|c| c.is_ascii()).collect();
    let b = output.len() as u32;
    if b > 0 {
        output.push('-');
    }
    let mut n = INITIAL_N;
    let mut delta: u32 = 0;
    let mut bias = INITIAL_BIAS;
    let mut h = b;
    let total = chars.len() as u32;
    while h < total {
        let m = chars
            .iter()
            .map(|&c| c as u32)
            .filter(|&c| c >= n)
            .min()?;
        delta = delta.checked_add((m - n).checked_mul(h + 1)?)?;
        n = m;
        for &c in &chars {
            let cp = c as u32;
            if cp < n {
                delta = delta.checked_add(1)?;
            } else if cp == n {
                let mut q = delta;
                let mut k = BASE;
                loop {
                    let t = if k <= bias {
                        TMIN
                    } else if k >= bias + TMAX {
                        TMAX
                    } else {
                        k - bias
                    };
                    if q < t {
                        break;
                    }
                    let _ = t;
                    output.push(digit(t + (q - t) % (BASE - t)));
                    q = (q - t) / (BASE - t);
                    k += BASE;
                }
                output.push(digit(q));
                bias = adapt(delta, h + 1, h == b);
                delta = 0;
                h += 1;
            }
        }
        delta += 1;
        n += 1;
    }
    Some(output)
}

fn ends_in_a_number(domain: &str) -> bool {
    if domain.is_empty() {
        return false;
    }
    let mut parts: Vec<&str> = domain.split('.').collect();
    if parts.last() == Some(&"") {
        parts.pop();
    }
    let Some(last) = parts.last().copied() else {
        return false;
    };
    if last.is_empty() {
        return false;
    }
    if last.bytes().all(|b| b.is_ascii_digit()) {
        return true;
    }
    if let Some(hex) = last.strip_prefix("0x").or_else(|| last.strip_prefix("0X")) {
        if !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return true;
        }
    }
    parse_ipv4_number(last).is_ok()
}

fn parse_ipv4_number(part: &str) -> Result<u64, UrlError> {
    if part.is_empty() {
        return Err(UrlError::InvalidHost);
    }
    let (digits, radix) = if let Some(hex) = part.strip_prefix("0x").or_else(|| part.strip_prefix("0X")) {
        (hex, 16)
    } else if part.len() >= 2 && part.starts_with('0') {
        (&part[1..], 8)
    } else {
        (part, 10)
    };
    if digits.is_empty() {
        return Ok(0);
    }
    let mut value: u64 = 0;
    for b in digits.bytes() {
        let digit = match b {
            b'0'..=b'9' => (b - b'0') as u64,
            b'a'..=b'f' => (b - b'a' + 10) as u64,
            b'A'..=b'F' => (b - b'A' + 10) as u64,
            _ => return Err(UrlError::InvalidHost),
        };
        if digit >= radix as u64 {
            return Err(UrlError::InvalidHost);
        }
        value = value
            .checked_mul(radix as u64)
            .and_then(|v| v.checked_add(digit))
            .ok_or(UrlError::InvalidHost)?;
    }
    Ok(value)
}

fn parse_ipv4(domain: &str) -> Result<String, UrlError> {
    let mut parts: Vec<&str> = domain.split('.').collect();
    if parts.last() == Some(&"") {
        parts.pop();
    }
    if parts.is_empty() || parts.len() > 4 {
        return Err(UrlError::InvalidHost);
    }
    let mut numbers = Vec::with_capacity(parts.len());
    for part in &parts {
        numbers.push(parse_ipv4_number(part)?);
    }
    let last = *numbers.last().unwrap();
    for &n in &numbers[..numbers.len() - 1] {
        if n > 255 {
            return Err(UrlError::InvalidHost);
        }
    }
    let max_last = 256u64.pow((5 - numbers.len()) as u32);
    if last >= max_last {
        return Err(UrlError::InvalidHost);
    }
    let mut ipv4 = last;
    for (i, n) in numbers[..numbers.len() - 1].iter().enumerate() {
        ipv4 += n << (8 * (3 - i));
    }
    if ipv4 > u32::MAX as u64 {
        return Err(UrlError::InvalidHost);
    }
    let v = ipv4 as u32;
    Ok(format!(
        "{}.{}.{}.{}",
        (v >> 24) & 0xff,
        (v >> 16) & 0xff,
        (v >> 8) & 0xff,
        v & 0xff
    ))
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
            1 => {
                if is_last {
                    segments.push("");
                }
            }
            2 => {
                if !segments.is_empty() {
                    segments.pop();
                }
                if is_last {
                    segments.push("");
                }
            }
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
        assert!(matches!(Url::parse("http:///"), Err(UrlError::InvalidHost)));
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

        // Tabs and newlines are stripped globally; special queries encode apostrophes.
        let url = Url::parse("https://example.com/a\tb?q=x\ny#z\rw").unwrap();
        assert_eq!(url.path, "/ab");
        assert_eq!(url.query.as_deref(), Some("q=xy"));
        assert_eq!(url.fragment.as_deref(), Some("zw"));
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
        assert_eq!(url.password.as_deref(), Some("p%3Aq"));
        assert_eq!(url.to_string(), "http://u:p%3Aq@example.com/");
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
        assert_eq!(url.to_string(), "http://user@example.com/");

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
        assert_eq!(url.host, "");
        assert_eq!(url.path, "/tmp/a.txt");
        assert_eq!(url.to_string(), "file:///tmp/a.txt");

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
        assert_eq!(spaced.path, "text/plain,hello world");
        assert_eq!(spaced.to_string(), "data:text/plain,hello world");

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
            "http://example.com/a/b/relative"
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
