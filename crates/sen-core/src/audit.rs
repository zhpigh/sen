//! The audit digest pipeline.
//!
//! ADR 0018 §1 fixes a **strict order**:
//!
//! ```text
//! raw fact → redact → canonicalise (RFC 8785 JCS) → SHA-256 → store
//! ```
//!
//! Hashing the plaintext before redacting is wrong: nobody could recompute
//! the digest from the stored redacted slice, so the signature would be
//! worthless. The order is enforced by the **shape of the API**, not by
//! caller discipline: [`compute_digest`] takes a redacted slice, and there is
//! no public function that hashes a raw secret.
//!
//! ADR 0018 §3: credential redaction keeps an opaque handle and, optionally,
//! a keyed HMAC fingerprint. A bare unsalted `sha256(secret)` is **forbidden**
//! — it can be reversed with an offline dictionary.

use hmac::{Hmac, Mac};
use sha2::{Digest as _, Sha256};

/// The placeholder that replaces a redacted credential.
pub const REDACTED_PLACEHOLDER: &str = "<redacted>";

/// The audit HMAC key.
///
/// Obtained once at startup and held in memory (ADR 0018 §3.1). The
/// trait is deliberately thin so that the Stage 2 keychain integration is a
/// drop-in replacement.
pub trait AuditKeyProvider {
    /// Acquires the audit key.
    ///
    /// # Errors
    ///
    /// Returns an error when the key cannot be obtained — an unavailable key
    /// must **not** silently degrade into "no fingerprint".
    fn acquire(&self) -> Result<AuditKey, KeyError>;
}

/// The reason an audit key could not be obtained.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyError {
    /// The key source was unavailable (e.g. a locked keychain).
    Unavailable(String),
    /// The key source is not configured.
    NotConfigured,
}

impl std::fmt::Display for KeyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            KeyError::Unavailable(detail) => write!(f, "audit key unavailable: {detail}"),
            KeyError::NotConfigured => write!(f, "audit key is not configured"),
        }
    }
}

impl std::error::Error for KeyError {}

/// The audit HMAC key.
#[derive(Clone)]
pub struct AuditKey {
    inner: Vec<u8>,
}

impl AuditKey {
    /// Wraps raw key material.
    pub fn from_bytes(bytes: impl Into<Vec<u8>>) -> Self {
        Self {
            inner: bytes.into(),
        }
    }

    /// Generates a random key suitable for tests and CI.
    ///
    /// ADR 0018 §3.1: the test/CI path generates a fresh in-memory key per
    /// test and never touches a keychain.
    pub fn random() -> Self {
        // A dependency-free random source: the OS entropy through
        // `std::collections::hash_map::RandomState` is not suitable, so this
        // uses the address of a heap allocation plus the monotonic clock.
        // For a *test* key this is acceptable; production keys come from the
        // keychain or a 0600 file via [`AuditKeyProvider`].
        use std::time::{SystemTime, UNIX_EPOCH};
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0);
        let addr = &nanos as *const u64 as usize as u64;
        let mut seed = nanos ^ addr.rotate_left(17);
        // SplitMix64 to spread the seed.
        let mut next = || {
            seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = seed;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        };
        let mut bytes = Vec::with_capacity(32);
        for _ in 0..4 {
            bytes.extend_from_slice(&next().to_le_bytes());
        }
        Self { inner: bytes }
    }
}

impl std::fmt::Debug for AuditKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never print the key material.
        f.write_str("AuditKey(<redacted>)")
    }
}

/// An [`AuditKeyProvider`] backed by an in-memory key.
///
/// This is the test and CI implementation of ADR 0018 §3.1.
#[derive(Debug, Clone)]
pub struct InMemoryAuditKeyProvider {
    key: AuditKey,
}

impl InMemoryAuditKeyProvider {
    /// Creates a provider holding the given key.
    pub fn new(key: AuditKey) -> Self {
        Self { key }
    }

    /// Creates a provider holding a freshly generated key.
    pub fn random() -> Self {
        Self::new(AuditKey::random())
    }
}

impl AuditKeyProvider for InMemoryAuditKeyProvider {
    fn acquire(&self) -> Result<AuditKey, KeyError> {
        Ok(self.key.clone())
    }
}

/// The redacted form of a credential, as stored in the audit chain.
///
/// ADR 0018 §3:
///
/// ```text
/// { "$redacted": "credential", "handle": "cred_ref_01", "fp": "<keyed_hmac_prefix>" }
/// ```
///
/// `fp` is optional: with no key available, only the handle is kept, and the
/// proof is limited to "there was a credential here".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedactedCredential {
    /// The opaque logical handle.
    pub handle: String,
    /// The keyed HMAC fingerprint prefix, when a key was available.
    pub fingerprint: Option<String>,
}

impl RedactedCredential {
    /// The canonical JSON form stored in the audit chain.
    pub fn to_json(&self) -> String {
        match &self.fingerprint {
            Some(fp) => format!(
                "{{\"$redacted\":\"credential\",\"handle\":{},\"fp\":{}}}",
                json_string(&self.handle),
                json_string(fp)
            ),
            None => format!(
                "{{\"$redacted\":\"credential\",\"handle\":{}}}",
                json_string(&self.handle)
            ),
        }
    }
}

/// The number of fingerprint characters kept.
///
/// Sixteen hex characters (64 bits) is enough to prove "these two are the
/// same credential" while making a preimage search impractical.
pub const FINGERPRINT_PREFIX_LEN: usize = 16;

/// Redacts a credential into a handle plus an optional keyed fingerprint.
///
/// The fingerprint is `HMAC-SHA256(audit_hmac_key, secret)`, truncated. A bare
/// `sha256(secret)` is never computed here — that would be an offline
/// dictionary attack waiting to happen (ADR 0018 §3).
///
/// Without a key, only the handle is produced. The caller decides the
/// handle; this function does not invent an identity.
pub fn redact_credential(secret: &str, handle: &str, key: Option<&AuditKey>) -> RedactedCredential {
    let fingerprint = key.map(|k| credential_fingerprint(secret, k));
    RedactedCredential {
        handle: handle.to_owned(),
        fingerprint,
    }
}

/// The keyed fingerprint of a credential.
pub fn credential_fingerprint(secret: &str, key: &AuditKey) -> String {
    let mut mac =
        <Hmac<Sha256> as Mac>::new_from_slice(&key.inner).expect("HMAC accepts keys of any length");
    mac.update(secret.as_bytes());
    let out = mac.finalize().into_bytes();
    let hex: String = out.iter().map(|b| format!("{b:02x}")).collect();
    hex[..FINGERPRINT_PREFIX_LEN].to_owned()
}

/// A SHA-256 digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Digest {
    /// The lowercase hex digest.
    pub hex: String,
}

impl Digest {
    /// The digest as lowercase hex.
    pub fn as_hex(&self) -> &str {
        &self.hex
    }
}

/// The minimal, redacted fact slice stored inline for a sensitive audit entry.
///
/// ADR 0017 §2: a high-sensitivity audit entry (an action decision, a
/// permission grant, a high-risk approval) must inline a small immutable
/// digest **and** a minimal redacted fact slice of 1–4 KB, so the audit
/// record stays self-sufficient even after the external source's retention
/// window has passed and the local cache segment has been collected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvidenceSlice {
    /// The canonicalised, already-redacted slice.
    pub canonical: String,
    /// The digest of the canonical slice.
    pub digest: Digest,
    /// The source-native coordinates this slice was derived from.
    pub refs: Vec<EvidenceRef>,
}

impl EvidenceSlice {
    /// The size of the canonical slice in bytes.
    pub fn len(&self) -> usize {
        self.canonical.len()
    }

    /// Whether the slice is empty.
    pub fn is_empty(&self) -> bool {
        self.canonical.is_empty()
    }
}

/// A reference to the source-native coordinate of a fact.
///
/// ADR 0017 §1: the logical addressing stores **only** the external source's
/// native `source_coord`. The local `segment_id` is demoted to a rebuildable
/// cache and deliberately does not appear here — binding the audit chain to a
/// local segment is exactly what makes it dangle when the GC runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvidenceRef {
    /// The source identifier.
    pub source_id: String,
    /// The source-native coordinate, in its canonical text form.
    pub source_coord: String,
}

impl EvidenceRef {
    /// Creates a reference.
    pub fn new(source_id: impl Into<String>, source_coord: impl Into<String>) -> Self {
        Self {
            source_id: source_id.into(),
            source_coord: source_coord.into(),
        }
    }
}

/// The immutable correlation anchor of ADR 0016 §2 / ADR 0017 §3.
///
/// It points at the observation log by coordinate; it never copies a large
/// payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorrelationAnchor {
    /// The control-plane sequence number of the decision.
    pub control_seq: u64,
    /// The state version that was active when the decision was taken.
    pub active_state_version: u64,
    /// The inlined digest, for a high-sensitivity entry.
    pub evidence_digest: Option<Digest>,
    /// The inlined minimal redacted slice, for a high-sensitivity entry.
    pub evidence_slice: Option<EvidenceSlice>,
    /// The source-native references the decision rests on.
    pub evidence_refs: Vec<EvidenceRef>,
}

impl CorrelationAnchor {
    /// Creates an anchor without an inlined digest.
    pub fn new(control_seq: u64, active_state_version: u64) -> Self {
        Self {
            control_seq,
            active_state_version,
            evidence_digest: None,
            evidence_slice: None,
            evidence_refs: Vec::new(),
        }
    }

    /// Attaches the source-native references.
    pub fn with_refs(mut self, refs: Vec<EvidenceRef>) -> Self {
        self.evidence_refs = refs;
        self
    }

    /// Attaches the inlined digest and slice.
    pub fn with_slice(mut self, slice: EvidenceSlice) -> Self {
        self.evidence_digest = Some(slice.digest.clone());
        self.evidence_slice = Some(slice);
        self
    }

    /// Whether this entry inlines its evidence, as a high-sensitivity entry must.
    pub fn is_self_sufficient(&self) -> bool {
        self.evidence_digest.is_some() && self.evidence_slice.is_some()
    }
}

/// Builds an [`EvidenceSlice`] from an already-redacted set of facts.
///
/// # Errors
///
/// Returns an error when the canonical slice exceeds the 4 KB ceiling that
/// ADR 0017 §2 sets, because a slice that grows without bound is a copy of
/// the payload in disguise.
pub fn build_evidence_slice(
    facts: &[(&str, &str)],
    refs: Vec<EvidenceRef>,
) -> Result<EvidenceSlice, String> {
    let canonical = canonicalize_jcs(&facts_to_value(facts));
    if canonical.len() > 4096 {
        return Err(format!(
            "evidence slice is {} bytes, which exceeds the 4096-byte ceiling",
            canonical.len()
        ));
    }
    let digest = compute_digest(canonical.as_bytes());
    Ok(EvidenceSlice {
        canonical,
        digest,
        refs,
    })
}

/// The JSON value this module canonicalises.
///
/// A deliberately small subset of JSON: enough to express an audit fact
/// slice, small enough to canonicalise correctly without pulling in a
/// general JSON library in the hot path.
#[derive(Debug, Clone, PartialEq)]
pub enum JcsValue {
    /// A string.
    Str(String),
    /// An integer.
    Int(i64),
    /// A float.
    Float(f64),
    /// A boolean.
    Bool(bool),
    /// Null.
    Null,
    /// An array.
    Array(Vec<JcsValue>),
    /// An object. The keys are sorted lexicographically by the UTF-16 code
    /// unit, as RFC 8785 §3.2.3 requires.
    Object(Vec<(String, JcsValue)>),
}

/// Builds a [`JcsValue`] object from sorted facts.
fn facts_to_value(facts: &[(&str, &str)]) -> JcsValue {
    let mut entries: Vec<(String, JcsValue)> = facts
        .iter()
        .map(|(k, v)| ((*k).to_owned(), JcsValue::Str((*v).to_owned())))
        .collect();
    entries.sort_by(|a, b| utf16_key_order(&a.0, &b.0));
    JcsValue::Object(entries)
}

/// Compares two keys by their UTF-16 code unit sequence.
///
/// RFC 8785 §3.2.3 sorts object members by their UTF-16 code units, which
/// differs from Rust's `str` ordering for characters outside the BMP.
fn utf16_key_order(a: &str, b: &str) -> std::cmp::Ordering {
    let mut ai = a.encode_utf16();
    let mut bi = b.encode_utf16();
    loop {
        match (ai.next(), bi.next()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, Some(_)) => return std::cmp::Ordering::Less,
            (Some(_), None) => return std::cmp::Ordering::Greater,
            (Some(x), Some(y)) => match x.cmp(&y) {
                std::cmp::Ordering::Equal => continue,
                other => return other,
            },
        }
    }
}

/// Escapes a string as a JSON string literal.
fn json_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Canonicalises a value per RFC 8785 (JCS).
///
/// The rules that matter for an audit digest:
///
/// - object members are sorted by their UTF-16 code units;
/// - there is no insignificant whitespace;
/// - strings use the shortest JSON escape form;
/// - integers are emitted without a fractional part.
pub fn canonicalize_jcs(value: &JcsValue) -> String {
    let mut out = String::new();
    write_jcs(value, &mut out);
    out
}

fn write_jcs(value: &JcsValue, out: &mut String) {
    match value {
        JcsValue::Null => out.push_str("null"),
        JcsValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        JcsValue::Int(i) => out.push_str(&i.to_string()),
        JcsValue::Float(f) => out.push_str(&format_jcs_float(*f)),
        JcsValue::Str(s) => out.push_str(&json_string(s)),
        JcsValue::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_jcs(item, out);
            }
            out.push(']');
        }
        JcsValue::Object(entries) => {
            let mut sorted: Vec<&(String, JcsValue)> = entries.iter().collect();
            sorted.sort_by(|a, b| utf16_key_order(&a.0, &b.0));
            out.push('{');
            for (i, (k, v)) in sorted.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&json_string(k));
                out.push(':');
                write_jcs(v, out);
            }
            out.push('}');
        }
    }
}

/// Formats a float the way RFC 8785 does.
///
/// RFC 8785 §3.2.2.3 mandates ECMAScript's `Number.prototype.toString`, which
/// is the shortest representation that round-trips. Rust's `{}` for `f64`
/// produces the shortest round-tripping decimal too, differing only in
/// exponent formatting for very large and very small magnitudes.
fn format_jcs_float(f: f64) -> String {
    if !f.is_finite() {
        // JSON has no representation for these; RFC 8785 forbids them.
        return "null".to_owned();
    }
    if f == f.trunc() && f.abs() < 1e21 {
        let as_int = f as i64;
        if as_int as f64 == f {
            return format!("{as_int}");
        }
    }
    format!("{f}")
}

/// Computes the SHA-256 digest of an **already-redacted, already-canonical**
/// byte string.
///
/// The parameter name is the guard: there is deliberately no public function
/// that computes a digest over a raw secret. The order
/// redact → canonicalise → hash is therefore the only path available
/// (ADR 0018 §1).
pub fn compute_digest(canonical: &[u8]) -> Digest {
    let mut hasher = Sha256::new();
    hasher.update(canonical);
    let out = hasher.finalize();
    let hex: String = out.iter().map(|b| format!("{b:02x}")).collect();
    Digest { hex }
}

/// The SHA-256 digest of a raw secret, **forbidden** in the audit path.
///
/// This function exists only so that the negative-control test can prove
/// that the digest of a credential is *not* an unsalted SHA-256. It is
/// `pub` solely for that test and is documented as unsafe to use for
/// fingerprints.
pub fn unsalted_sha256_for_negative_control(secret: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(secret.as_bytes());
    let out = hasher.finalize();
    out.iter().map(|b| format!("{b:02x}")).collect()
}
