//! `sen-i18n` — the localisation layer.
//!
//! # The dual-layer envelope
//!
//! Every user-visible outcome is delivered as a **two-layer envelope**:
//!
//! - the **machine layer** carries fixed English keys (`ok`, `code`, `step_id`,
//!   `retryable`, `facts`, `active_locale`) that machines can act on without
//!   parsing prose;
//! - the **human layer** carries localised `message` and `next_action`.
//!
//! This is the flx/mgo measured practice, and it is what makes ADR 0005 §4's
//! rule enforceable: the backend only ever emits *codes*; the prose lives in
//! the locale files.
//!
//! # The CJK leak guard
//!
//! [`leak`] is the executable form of ADR 0005's second-layer gate. It finds
//! CJK characters and UI emoji in text that is supposed to be non-CJK — the
//! backend source, any non-CJK locale file, and the `en` rendering path.
//!
//! # What this crate must not do
//!
//! Business tests must never assert natural-language prose. They assert the
//! *semantic code* and that the key sets of two locales have a symmetric
//! difference of zero. Prose changes then never turn a test red.

pub mod envelope;
pub mod leak;
pub mod locale;

pub use envelope::{Envelope, MachineLayer, Outcome};
pub use leak::{LeakFinding, LeakReport, Leaks, cjk_characters, contains_cjk, emoji_characters};
pub use locale::{
    Direction, LanguageEntry, LanguageIndex, MessageBundle, language_entries, locale_index,
};
