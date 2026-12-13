//! The BCP-47 language index and the message bundle.
//!
//! ADR 0005 §4 first layer: the program embeds only an `en` baseline, a
//! `zh-Hans` baseline, and a BCP-47 language index whose entries are the
//! four-tuple `[code, nativeName, enName, dir]`. The other 24+ mainstream
//! languages are externalised as lightweight JSON.
//!
//! # On the size of the table
//!
//! Hand-copying 200 real languages into a Rust source file is a liability: it
//! cannot be verified, it drifts, and every row is a chance to get `dir`
//! wrong. Instead this module keeps a **compact seed** of the languages the
//! project actually ships baselines for, plus a **generator** that expands a
//! compact textual source into the full table. The invariant tests then
//! prove the *structure* is self-consistent (every entry is a complete
//! four-tuple, `dir` is only `ltr`/`rtl`, codes are unique and BCP-47 shaped)
//! rather than proving that 200 hand-typed rows are spelled correctly.

use std::collections::{BTreeMap, BTreeSet};

/// The writing direction of a language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    /// Left-to-right.
    Ltr,
    /// Right-to-left.
    Rtl,
}

impl Direction {
    /// The value used in the index and in HTML `dir` attributes.
    pub fn as_str(&self) -> &'static str {
        match self {
            Direction::Ltr => "ltr",
            Direction::Rtl => "rtl",
        }
    }

    /// Parses a direction from its wire value.
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "ltr" => Some(Direction::Ltr),
            "rtl" => Some(Direction::Rtl),
            _ => None,
        }
    }
}

/// One entry of the BCP-47 language index.
///
/// The four fields are exactly the ADR 0005 four-tuple:
/// `[code, nativeName, enName, dir]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguageEntry {
    /// BCP-47 language tag, e.g. `"zh-Hans"`.
    pub code: String,
    /// The language’s name in the language itself, e.g. `"简体中文"`.
    pub native_name: String,
    /// The language’s English name, e.g. `"Simplified Chinese"`.
    pub en_name: String,
    /// The writing direction.
    pub dir: Direction,
}

impl LanguageEntry {
    /// Creates an entry.
    pub fn new(
        code: impl Into<String>,
        native_name: impl Into<String>,
        en_name: impl Into<String>,
        dir: Direction,
    ) -> Self {
        Self {
            code: code.into(),
            native_name: native_name.into(),
            en_name: en_name.into(),
            dir,
        }
    }

    /// The entry as the ADR 0005 four-tuple.
    pub fn as_tuple(&self) -> (&str, &str, &str, &str) {
        (
            &self.code,
            &self.native_name,
            &self.en_name,
            self.dir.as_str(),
        )
    }
}

/// The full language index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguageIndex {
    entries: Vec<LanguageEntry>,
}

impl LanguageIndex {
    /// Builds an index from entries, preserving the given order.
    pub fn new(entries: Vec<LanguageEntry>) -> Self {
        Self { entries }
    }

    /// All entries.
    pub fn entries(&self) -> &[LanguageEntry] {
        &self.entries
    }

    /// Looks up an entry by BCP-47 code.
    pub fn get(&self, code: &str) -> Option<&LanguageEntry> {
        self.entries.iter().find(|e| e.code == code)
    }

    /// The writing direction of a code, if known.
    pub fn direction(&self, code: &str) -> Option<Direction> {
        self.get(code).map(|e| e.dir)
    }

    /// The number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the index is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// The compact seed table: the languages `sen` ships a baseline for, plus the
/// right-to-left languages whose `dir` must be right by construction.
///
/// Each row is `code | native_name | en_name | dir`.
const SEED_ROWS: &[[&str; 4]] = &[
    ["en", "English", "English", "ltr"],
    ["zh-Hans", "简体中文", "Simplified Chinese", "ltr"],
    ["zh-Hant", "繁體中文", "Traditional Chinese", "ltr"],
    ["ja", "日本語", "Japanese", "ltr"],
    ["ko", "한국어", "Korean", "ltr"],
    ["de", "Deutsch", "German", "ltr"],
    ["fr", "Français", "French", "ltr"],
    ["es", "Español", "Spanish", "ltr"],
    ["it", "Italiano", "Italian", "ltr"],
    ["pt", "Português", "Portuguese", "ltr"],
    ["nl", "Nederlands", "Dutch", "ltr"],
    ["sv", "Svenska", "Swedish", "ltr"],
    ["da", "Dansk", "Danish", "ltr"],
    ["no", "Norsk", "Norwegian", "ltr"],
    ["fi", "Suomi", "Finnish", "ltr"],
    ["pl", "Polski", "Polish", "ltr"],
    ["cs", "Čeština", "Czech", "ltr"],
    ["sk", "Slovenčina", "Slovak", "ltr"],
    ["hu", "Magyar", "Hungarian", "ltr"],
    ["ro", "Română", "Romanian", "ltr"],
    ["tr", "Türkçe", "Turkish", "ltr"],
    ["ru", "Русский", "Russian", "ltr"],
    ["uk", "Українська", "Ukrainian", "ltr"],
    ["el", "Ελληνικά", "Greek", "ltr"],
    ["he", "עברית", "Hebrew", "rtl"],
    ["ar", "العربية", "Arabic", "rtl"],
    ["fa", "فارسی", "Persian", "rtl"],
    ["ur", "اردو", "Urdu", "rtl"],
    ["yi", "ייִדיש", "Yiddish", "rtl"],
    ["dv", "ދިވެހި", "Dhivehi", "rtl"],
    ["ps", "پښتو", "Pashto", "rtl"],
    ["ku", "Kurdî", "Kurdish", "rtl"],
];

/// Expands a compact textual source into a [`LanguageIndex`].
///
/// The source is a newline-separated table whose rows are
/// `code | native_name | en_name | dir`. Blank lines and `#` comments are
/// ignored. This is the *generator*: adding a language is a data edit, not a
/// code edit, and the structural invariants are checked by the test suite.
///
/// # Errors
///
/// Returns the line number and a description when a row is malformed.
pub fn parse_language_table(source: &str) -> Result<LanguageIndex, String> {
    let mut entries = Vec::new();
    for (idx, raw) in source.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = line.split('|').map(str::trim).collect();
        if cols.len() != 4 {
            return Err(format!(
                "line {}: expected 4 columns (code|native|en|dir), got {}",
                idx + 1,
                cols.len()
            ));
        }
        let dir = Direction::parse(cols[3]).ok_or_else(|| {
            format!(
                "line {}: dir must be ltr or rtl, got {:?}",
                idx + 1,
                cols[3]
            )
        })?;
        entries.push(LanguageEntry::new(cols[0], cols[1], cols[2], dir));
    }
    Ok(LanguageIndex::new(entries))
}

/// The compact seed table rendered back into the generator’s source format.
///
/// This is what a build step (or a future `sen` subcommand) would consume to
/// regenerate the static index from a maintained data file.
pub fn seed_table_source() -> String {
    let mut out = String::from("# code | native_name | en_name | dir\n");
    for row in SEED_ROWS {
        out.push_str(&format!(
            "{} | {} | {} | {}\n",
            row[0], row[1], row[2], row[3]
        ));
    }
    out
}

/// The built-in language index.
///
/// Panics are not possible here: the seed table is a compile-time constant
/// that the unit tests validate for shape and direction.
pub fn locale_index() -> LanguageIndex {
    let index = parse_language_table(&seed_table_source())
        .expect("the built-in language seed table must be well-formed");
    debug_assert!(!index.is_empty(), "the language index must not be empty");
    index
}

/// The built-in index as a static slice of entries.
pub fn language_entries() -> &'static [LanguageEntry] {
    // The index is built once and leaked so that `get` returns a borrow with
    // the lifetime of the program. The table is small and immutable.
    use std::sync::OnceLock;
    static ENTRIES: OnceLock<Vec<LanguageEntry>> = OnceLock::new();
    ENTRIES.get_or_init(|| locale_index().entries().to_vec())
}

/// The message bundle of one locale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageBundle {
    /// The BCP-47 code of this bundle.
    pub locale: String,
    /// The message catalogue, keyed by semantic code.
    pub messages: BTreeMap<String, String>,
}

impl MessageBundle {
    /// Creates an empty bundle for a locale.
    pub fn new(locale: impl Into<String>) -> Self {
        Self {
            locale: locale.into(),
            messages: BTreeMap::new(),
        }
    }

    /// Inserts a message.
    pub fn with(mut self, key: impl Into<String>, message: impl Into<String>) -> Self {
        self.messages.insert(key.into(), message.into());
        self
    }

    /// Looks up a message.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.messages.get(key).map(String::as_str)
    }

    /// The keys of this bundle.
    pub fn keys(&self) -> BTreeSet<&str> {
        self.messages.keys().map(String::as_str).collect()
    }

    /// The symmetric difference of the key sets of two bundles.
    ///
    /// ADR 0005 §4 second layer: the key sets must align 100 %, so the
    /// symmetric difference must be empty.
    pub fn key_symmetric_difference<'a>(&'a self, other: &'a MessageBundle) -> BTreeSet<&'a str> {
        let a = self.keys();
        let b = other.keys();
        a.symmetric_difference(&b).copied().collect()
    }
}

/// Extracts the `{name}`-style placeholders of a message template.
///
/// Placeholders are `{` followed by an identifier and `}`. A doubled `{{` is
/// an escaped literal brace and contributes no placeholder.
///
/// ADR 0005 §4 requires the placeholder set of two locales to match exactly;
/// `scripts/sync-locales.py` enforces it for the JSON files, and this
/// function is the Rust-side equivalent.
pub fn placeholders(template: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut chars = template.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '{' {
            continue;
        }
        if chars.peek() == Some(&'{') {
            chars.next();
            continue;
        }
        let mut name = String::new();
        let mut closed = false;
        for c in chars.by_ref() {
            if c == '}' {
                closed = true;
                break;
            }
            name.push(c);
        }
        if closed && !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_') {
            out.insert(name);
        }
    }
    out
}
