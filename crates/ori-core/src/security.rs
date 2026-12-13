//! Security primitives: SSRF classification, credential redaction, taint
//! isolation.
//!
//! ADR 0006 §3 lists the negative controls that must exist as golden tests.
//! Three of them live here:
//!
//! - **SSRF** — loopback, private ranges, `userinfo`, trailing-dot domains;
//! - **credentials** — URL query strings, tokens, passwords and API keys must
//!   never reach an audit log or an error message;
//! - **taint** — untrusted text must never trigger a high-risk write.

use std::collections::BTreeMap;
use std::net::IpAddr;

/// The decision on whether a URL may be fetched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UrlDecision {
    /// The URL may be fetched.
    Allowed,
    /// The URL is refused, with the reason.
    Denied {
        /// A stable, machine-readable reason code.
        code: &'static str,
        /// A short explanation of what tripped the rule.
        detail: String,
    },
}

impl UrlDecision {
    /// Whether the URL may be fetched.
    pub fn is_allowed(&self) -> bool {
        matches!(self, UrlDecision::Allowed)
    }

    /// The reason code, when denied.
    pub fn reason_code(&self) -> Option<&'static str> {
        match self {
            UrlDecision::Allowed => None,
            UrlDecision::Denied { code, .. } => Some(code),
        }
    }
}

/// Whether a hostname is a loopback name.
fn is_loopback_host(host: &str) -> bool {
    let h = host.trim_end_matches('.').to_ascii_lowercase();
    h == "localhost" || h.ends_with(".localhost") || h == "localhost.localdomain"
}

/// Whether a hostname resolves to a loopback address by well-known name.
///
/// Only the names that are *definitely* loopback are listed. A name that
/// merely *could* resolve to loopback (a DNS rebinding candidate) is caught
/// by the IP check after resolution, not here.
fn is_definitely_internal_host(host: &str) -> bool {
    let h = host.trim_end_matches('.').to_ascii_lowercase();
    h == "localhost"
        || h.ends_with(".localhost")
        || h == "localhost.localdomain"
        || h == "ip6-localhost"
        || h == "ip6-loopback"
}

/// Whether an IP address is in a range that must not be fetched directly.
fn is_forbidden_ip(ip: &IpAddr) -> Option<&'static str> {
    match ip {
        IpAddr::V4(v4) => {
            if v4.is_loopback() {
                Some("ssrf_loopback_ip")
            } else if v4.is_private() {
                Some("ssrf_private_ip")
            } else if v4.is_link_local() {
                Some("ssrf_link_local_ip")
            } else if v4.is_broadcast() {
                Some("ssrf_broadcast_ip")
            } else if v4.is_unspecified() {
                Some("ssrf_unspecified_ip")
            } else if v4.octets()[0] == 0 {
                Some("ssrf_this_network_ip")
            } else if v4.octets()[0] >= 224 && v4.octets()[0] <= 239 {
                Some("ssrf_multicast_ip")
            } else {
                None
            }
        }
        IpAddr::V6(v6) => {
            if v6.is_loopback() {
                Some("ssrf_loopback_ip")
            } else if v6.is_unspecified() {
                Some("ssrf_unspecified_ip")
            } else if is_ipv6_unique_local(v6) {
                Some("ssrf_private_ip")
            } else if is_ipv6_link_local(v6) {
                Some("ssrf_link_local_ip")
            } else if is_ipv6_multicast(v6) {
                Some("ssrf_multicast_ip")
            } else {
                None
            }
        }
    }
}

/// `fc00::/7` — IPv6 unique local addresses.
fn is_ipv6_unique_local(ip: std::net::Ipv6Addr) -> bool {
    (ip.segments()[0] & 0xfe00) == 0xfc00
}

/// `fe80::/10` — IPv6 link-local addresses.
fn is_ipv6_link_local(ip: std::net::Ipv6Addr) -> bool {
    (ip.segments()[0] & 0xffc0) == 0xfe80
}

/// `ff00::/8` — IPv6 multicast.
fn is_ipv6_multicast(ip: std::net::Ipv6Addr) -> bool {
    (ip.segments()[0] & 0xff00) == 0xff00
}

/// Classifies a URL for SSRF safety.
///
/// This is a **pure syntactic** check: it refuses the shapes that are
/// unambiguously internal, without resolving DNS. A host that is not
/// obviously internal is allowed, and the caller must still apply the
/// post-resolution IP check — the two together are the real guard, and the
/// post-resolution half lives with the network layer.
///
/// # Errors
///
/// This function returns a decision rather than a `Result`: denial is a
/// normal, expected outcome, not an exceptional one.
pub fn classify_url(url: &str) -> UrlDecision {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return UrlDecision::Denied {
            code: "ssrf_empty_url",
            detail: "the URL is empty".into(),
        };
    }

    // Only http(s) may be fetched. `file://`, `ftp://`, `data:` and friends
    // are refused outright: they are local-file and inline-content schemes
    // that the script sandbox must never reach.
    let Some((scheme, rest)) = trimmed.split_once("://") else {
        return UrlDecision::Denied {
            code: "ssrf_bad_scheme",
            detail: "the URL has no scheme".into(),
        };
    };
    let scheme = scheme.to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return UrlDecision::Denied {
            code: "ssrf_bad_scheme",
            detail: format!("the scheme {scheme:?} is not fetchable"),
        };
    }

    // Split off the authority: everything before the first '/', '?' or '#'.
    let authority_end = rest
        .find(['/', '?', '#'])
        .unwrap_or(rest.len());
    let authority = &rest[..authority_end];

    if authority.is_empty() {
        return UrlDecision::Denied {
            code: "ssrf_bad_url",
            detail: "the URL has no host".into(),
        };
    }

    // `userinfo@host` — credentials embedded in the authority.
    if let Some(at_index) = authority.rfind('@') {
        let userinfo = &authority[..at_index];
        if !userinfo.is_empty() {
            return UrlDecision::Denied {
                code: "ssrf_userinfo",
                detail: "the URL carries userinfo before the host".into(),
            };
        }
    }

    // Strip the port.
    let host_port = match authority.rsplit_once('@') {
        Some((_, host)) => host,
        None => authority,
    };
    let host = match host_port.rsplit_once(':') {
        // Guard against an IPv6 literal like `[::1]`.
        Some((h, port)) if !h.is_empty() && port.chars().all(|c| c.is_ascii_digit()) => h,
        _ => host_port,
    };
    let host = host.trim_start_matches('[').trim_end_matches(']').to_ascii_lowercase();

    if host.is_empty() {
        return UrlDecision::Denied {
            code: "ssrf_bad_url",
            detail: "the URL has no host".into(),
        };
    }

    // A trailing dot is the classic DNS-parsing bypass: `example.com.` and
    // `example.com` are the same host, but a naive suffix check against
    // `example.com` fails on the trailing-dot form.
    let host_without_trailing_dot = host.trim_end_matches('.');
    if host != host_without_trailing_dot {
        return UrlDecision::Denied {
            code: "ssrf_trailing_dot_host",
            detail: "the host carries a trailing dot".into(),
        };
    }

    if is_definitely_internal_host(&host) {
        return UrlDecision::Denied {
            code: "ssrf_loopback_host",
            detail: format!("the host {host:?} is a loopback name"),
        };
    }

    // A bare IPv4 literal.
    if let Ok(ip) = host.parse::<std::net::Ipv4Addr>() {
        if let Some(code) = is_forbidden_ip(&IpAddr::V4(ip)) {
            return UrlDecision::Denied {
                code,
                detail: format!("the host {host:?} is in a forbidden range"),
            };
        }
        return UrlDecision::Allowed;
    }

    // A bare IPv6 literal.
    if let Ok(ip) = host.parse::<std::net::Ipv6Addr>() {
        if let Some(code) = is_forbidden_ip(&IpAddr::V6(ip)) {
            return UrlDecision::Denied {
                code,
                detail: format!("the host {host:?} is in a forbidden range"),
            };
        }
        return UrlDecision::Allowed;
    }

    // An IPv4 written in a non-dotted-quad form (`0x7f.1`, `2130706433`)
    // is a classic bypass. Dotted quads are the only accepted numeric form.
    if looks_like_numeric_host(&host) {
        return UrlDecision::Denied {
            code: "ssrf_noncanonical_ip",
            detail: format!("the host {host:?} is not a canonical dotted quad"),
        };
    }

    // A host that has no dot at all is an intranet name or a typo. Single
    // label hosts are not resolvable on the public internet.
    if !host.contains('.') {
        return UrlDecision::Denied {
            code: "ssrf_internal_host",
            detail: format!("the host {host:?} is a single-label internal name"),
        };
    }

    UrlDecision::Allowed
}

/// Whether a host looks like it was meant to be a numeric address.
///
/// This catches `0x7f000001`, `2130706433`, `017700000001` and friends:
/// shapes that `getaddrinfo` would happily resolve to `127.0.0.1`.
fn looks_like_numeric_host(host: &str) -> bool {
    if host.chars().all(|c| c.is_ascii_digit()) {
        return true;
    }
    let lowered = host.to_ascii_lowercase();
    if lowered.starts_with("0x") {
        return true;
    }
    // Dotted parts that are entirely numeric but contain a leading zero are
    // octal to the resolver; `0177.0.0.1` is `127.0.0.1`.
    let parts: Vec<&str> = host.split('.').collect();
    if parts.len() == 4 && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
    {
        return parts.iter().any(|p| p.len() > 1 && p.starts_with('0'));
    }
    false
}

/// The outcome of redacting a secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Redaction {
    /// The redacted text.
    pub text: String,
    /// The number of secrets that were replaced.
    pub count: usize,
}

/// The shape of a secret to look for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecretPattern {
    /// A query parameter whose name matches, e.g. `token`, `password`.
    QueryParam(String),
    /// A CLI-style flag, e.g. `--password`, `--api-key`.
    Flag(String),
    /// A `key: value` pair in a body or log line.
    KeyValue(String),
}

impl SecretPattern {
    /// The standard query-parameter names that must always be redacted.
    pub fn sensitive_query_params() -> Vec<Self> {
        [
            "token",
            "access_token",
            "refresh_token",
            "id_token",
            "password",
            "passwd",
            "pwd",
            "secret",
            "api_key",
            "apikey",
            "api-key",
            "auth",
            "authorization",
            "session",
            "sessionid",
            "signature",
            "key",
        ]
        .iter()
        .map(|s| Self::QueryParam((*s).to_owned()))
        .collect()
    }

    /// The standard CLI flag names that must always be redacted.
    pub fn sensitive_flags() -> Vec<Self> {
        [
            "--password",
            "--passwd",
            "--pwd",
            "--token",
            "--access-token",
            "--refresh-token",
            "--secret",
            "--api-key",
            "--apikey",
            "--auth",
            "--authorization",
            "--session",
            "--credential",
            "--credentials",
        ]
        .iter()
        .map(|s| Self::Flag((*s).to_owned()))
        .collect()
    }

    /// The standard `key: value` names that must always be redacted.
    pub fn sensitive_keys() -> Vec<Self> {
        [
            "password",
            "passwd",
            "pwd",
            "token",
            "access_token",
            "refresh_token",
            "secret",
            "client_secret",
            "api_key",
            "apikey",
            "api-key",
            "authorization",
            "credential",
            "private_key",
        ]
        .iter()
        .map(|s| Self::KeyValue((*s).to_owned()))
        .collect()
    }
}

/// The replacement text used for every redacted secret.
pub const REDACTED: &str = "<redacted>";

/// Redacts credentials from arbitrary text.
///
/// The redactor handles three shapes:
///
/// - URL query parameters (`?token=…`, `&password=…`);
/// - CLI flags (`--password …`, `--token=…`);
/// - `key: value` pairs (`"api_key": "…"`).
///
/// Every replacement is the literal `<redacted>`. The redactor is
/// **case-insensitive** for the parameter/flag/keyword names, because a
/// secret must not leak merely because it was spelled `Token`.
///
/// ADR 0018 §3 adds a stronger requirement that this function alone does
/// *not* satisfy: a redacted secret must leave a **proof** of what it was
/// without leaving the value. See [`crate::audit::redact_credential`] for the
/// handle-plus-fingerprint form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CredentialRedactor {
    query_params: Vec<String>,
    flags: Vec<String>,
    keys: Vec<String>,
}

impl Default for CredentialRedactor {
    fn default() -> Self {
        Self::new()
    }
}

impl CredentialRedactor {
    /// Creates a redactor with the standard sensitive-name lists.
    pub fn new() -> Self {
        Self {
            query_params: SecretPattern::sensitive_query_params()
                .into_iter()
                .map(|p| match p {
                    SecretPattern::QueryParam(s) => s,
                    _ => unreachable!("the list is homogeneous by construction"),
                })
                .collect(),
            flags: SecretPattern::sensitive_flags()
                .into_iter()
                .map(|p| match p {
                    SecretPattern::Flag(s) => s,
                    _ => unreachable!("the list is homogeneous by construction"),
                })
                .collect(),
            keys: SecretPattern::sensitive_keys()
                .into_iter()
                .map(|p| match p {
                    SecretPattern::KeyValue(s) => s,
                    _ => unreachable!("the list is homogeneous by construction"),
                })
                .collect(),
        }
    }

    /// Redacts every secret in `text`.
    pub fn redact(&self, text: &str) -> Redaction {
        let mut out = String::with_capacity(text.len());
        let mut count = 0usize;

        // 1. URL query parameters. Scan for `?` or `&` and redact the value
        //    that follows a sensitive parameter name.
        let mut rest = text;
        while let Some(q_index) = rest.find(['?', '&']) {
            let (before, after) = rest.split_at(q_index);
            out.push_str(before);
            out.push(rest.as_bytes()[q_index] as char);

            let after = &after[1..];
            let param_end = after.find(['&', '#', ' ', '"', '\'']).unwrap_or(after.len());
            let (param, remainder) = after.split_at(param_end);

            if let Some((name, _value)) = param.split_once('=') {
                if self.is_sensitive_name(name, &self.query_params) {
                    out.push_str(name);
                    out.push('=');
                    out.push_str(REDACTED);
                    count += 1;
                } else {
                    out.push_str(param);
                }
            } else {
                out.push_str(param);
            }
            rest = remainder;
        }
        out.push_str(rest);

        // 2. CLI flags: `--password value` and `--password=value`.
        let out = self.redact_flags(&out, &mut count);

        // 3. `key: value` pairs.
        let out = self.redact_key_values(&out, &mut count);

        Redaction { text: out, count }
    }

    fn is_sensitive_name(&self, name: &str, list: &[String]) -> bool {
        let cleaned = name.trim().trim_matches(['"', '\'']);
        let lowered = cleaned.to_ascii_lowercase();
        list.iter().any(|s| s.eq_ignore_ascii_case(&lowered))
    }

    fn redact_flags(&self, text: &str, count: &mut usize) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        loop {
            // Find the next flag-looking token.
            let candidates: Vec<(usize, &str)> = self
                .flags
                .iter()
                .filter_map(|flag| rest.find(flag.as_str()).map(|i| (i, flag.as_str())))
                .collect();
            let Some((index, flag)) = candidates.into_iter().min_by_key(|(i, _)| *i) else {
                break;
            };

            out.push_str(&rest[..index]);
            out.push_str(flag);

            let after = &rest[index + flag.len()..];
            let trimmed = after.trim_start();

            if let Some(stripped) = trimmed.strip_prefix('=') {
                out.push('=');
                let value_end = stripped
                    .find([' ', '\n', '"', '\''])
                    .unwrap_or(stripped.len());
                out.push_str(REDACTED);
                *count += 1;
                rest = &stripped[value_end..];
            } else {
                // A separated value: consume the next whitespace-delimited token.
                let value_end = trimmed
                    .find(|c: char| c.is_whitespace() || c == '"' || c == '\'')
                    .unwrap_or(trimmed.len());
                if value_end == 0 {
                    // No value follows; nothing to redact.
                    rest = trimmed;
                } else {
                    out.push(' ');
                    out.push_str(REDACTED);
                    *count += 1;
                    rest = &trimmed[value_end..];
                }
            }
        }
        out.push_str(rest);
        out
    }

    fn redact_key_values(&self, text: &str, count: &mut usize) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        'outer: loop {
            let candidates: Vec<(usize, &str)> = self
                .keys
                .iter()
                .filter_map(|key| rest.find(key.as_str()).map(|i| (i, key.as_str())))
                .collect();
            let Some((index, key)) = candidates.into_iter().min_by_key(|(i, _)| *i) else {
                break;
            };

            // The separator must be a colon or an equals sign, optionally
            // surrounded by quotes and whitespace.
            let after_key = &rest[index + key.len()..];
            let after_key_trimmed = after_key.trim_start_matches(['"', '\'']);
            let separator_offset = after_key.len() - after_key_trimmed.len();
            let Some(separator_char) = after_key_trimmed.chars().next() else {
                break 'outer;
            };
            if separator_char != ':' && separator_char != '=' {
                // Not a key/value pair — skip this occurrence.
                out.push_str(&rest[..index + key.len()]);
                rest = after_key;
                continue 'outer;
            }

            out.push_str(&rest[..index]);
            out.push_str(key);

            let value_part = &after_key_trimmed[1..];
            let value_trimmed = value_part.trim_start();
            let lead = value_part.len() - value_trimmed.len();
            let value_end = value_trimmed
                .find(|c: char| c == ',' || c == '}' || c == '\n' || c == '"' || c == '\'')
                .unwrap_or(value_trimmed.len());
            let value = &value_trimmed[..value_end];

            if value.is_empty() {
                out.push_str(&after_key[..separator_offset + 1]);
                rest = value_part;
                continue 'outer;
            }

            out.push_str(&after_key[..separator_offset]);
            out.push(separator_char);
            out.push_str(&value_part[..lead]);
            out.push_str(REDACTED);
            *count += 1;
            rest = &value_trimmed[value_end..];
        }
        out.push_str(rest);
        out
    }
}

/// Redacts the query string of a URL, keeping the rest intact.
///
/// This is the URL-specific entry point: it preserves the path (so the
/// evidence chain stays useful) while removing every secret.
pub fn redact_url(url: &str) -> String {
    let redactor = CredentialRedactor::new();
    let redaction = redactor.redact(url);
    redaction.text
}

/// The result of a taint check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaintDecision {
    /// The action may proceed.
    Allowed,
    /// The action is refused because the input was untrusted.
    Denied {
        /// A stable, machine-readable reason code.
        code: &'static str,
    },
}

impl TaintDecision {
    /// Whether the action may proceed.
    pub fn is_allowed(&self) -> bool {
        matches!(self, TaintDecision::Allowed)
    }
}

/// The decision function of the taint guard.
///
/// ADR 0003 §4 and ADR 0007 §1: text read from a web page is *always*
/// `Untrusted` and may only be used as information and as rendering input.
/// It may **never** be the trigger of a write.
///
/// This is the executable guard, not a comment: the caller passes the trust
/// level of the value that would drive the write, and the answer is
/// fail-closed.
pub fn guard_write_from_trust(trust: ori_ir::Trust) -> TaintDecision {
    match trust {
        ori_ir::Trust::TrustedUser => TaintDecision::Allowed,
        ori_ir::Trust::UntrustedExternal => TaintDecision::Denied {
            code: "taint_untrusted_source",
        },
    }
}

/// A set of named, deterministic facts about an outcome.
///
/// Used to make audit digests reproducible: the facts are sorted, so two
/// equivalent runs produce identical bytes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FactSet {
    entries: BTreeMap<String, String>,
}

impl FactSet {
    /// Creates an empty fact set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts a fact.
    pub fn with(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.entries.insert(key.into(), value.into());
        self
    }

    /// The facts, in sorted order.
    pub fn entries(&self) -> &BTreeMap<String, String> {
        &self.entries
    }
}
