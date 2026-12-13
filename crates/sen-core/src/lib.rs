//! `sen-core` — the 4D-pure world model (ADR 0002 layer ②).
//!
//! This crate holds the **logic** that [`sen_ir`] deliberately does not:
//!
//! - [`timeline`] — the unified nanosecond-aligned timeline and its merge;
//! - [`projection`] — the pure `project(sample, target_dims)` function;
//! - [`adapter`] — the read-only-first adapter trait and the permission
//!   gateway;
//! - [`security`] — SSRF classification, credential redaction and the taint
//!   guard;
//! - [`audit`] — the digest pipeline of ADR 0018 (redact → canonicalise →
//!   hash) and the correlation anchor of ADR 0016/0017;
//! - [`time_guard`] — the bounded TTL and the non-truncating duration
//!   conversion of ADR 0012 §4.
//!
//! # Dependency direction
//!
//! `sen-core` depends on `sen-ir` and `sen-i18n` only. It never depends on
//! `sen-script`, `sen-render` or `sen-compat` (ADR 0002).

pub mod adapter;
pub mod audit;
pub mod ingress;
pub mod projection;
pub mod security;
pub mod time_guard;
pub mod timeline;

pub use adapter::{
    Adapter, AdapterError, Capability, Permission, PermissionGateway, Scope, WriteRequest,
};
pub use audit::{
    AuditKey, AuditKeyProvider, CorrelationAnchor, Digest, EvidenceRef, EvidenceSlice,
    InMemoryAuditKeyProvider, canonicalize_jcs, compute_digest, redact_credential,
};
pub use projection::{ProjectionError, project};
pub use security::{
    CredentialRedactor, Redaction, SecretPattern, UrlDecision, classify_url, redact_url,
};
pub use time_guard::{DurationBounds, to_nanos_u64};
pub use timeline::{TimelineEntry, merge_sorted};
