//! The CJK and emoji leak guard.
//!
//! ADR 0005 §4 second layer: the Rust gate `i18n_cjk_leak_guard` scans the
//! backend source, all **non-CJK** locale files, and the `en` rendering path,
//! and hard-asserts **zero** CJK characters leaked. It also rejects UI
//! cartoon emoji.
//!
//! This module is the executable part of that gate; the test that drives it
//! is `tests/i18n_cjk_leak_guard.rs`.

/// The CJK Unicode blocks that must not appear in non-CJK contexts.
///
/// The ranges are deliberately explicit rather than a blanket
/// `is_alphabetic`-style test: they cover Han (including extension A and
/// the compatibility block), Hiragana, Katakana, Hangul, and the CJK
/// punctuation and fullwidth forms.
const CJK_RANGES: &[(u32, u32)] = &[
    (0x3000, 0x303F),   // CJK symbols and punctuation
    (0x3040, 0x309F),   // Hiragana
    (0x30A0, 0x30FF),   // Katakana
    (0x3100, 0x312F),   // Bopomofo
    (0x3130, 0x318F),   // Hangul compatibility Jamo
    (0x31C0, 0x31EF),   // CJK strokes
    (0x3200, 0x32FF),   // Enclosed CJK letters and months
    (0x3400, 0x4DBF),   // CJK extension A
    (0x4E00, 0x9FFF),   // CJK unified ideographs
    (0xF900, 0xFAFF),   // CJK compatibility ideographs
    (0xFE30, 0xFE4F),   // CJK compatibility forms
    (0xFF00, 0xFFEF),   // Halfwidth and fullwidth forms
    (0xAC00, 0xD7AF),   // Hangul syllables
    (0x20000, 0x2A6DF), // CJK extension B
];

/// Emoji code point ranges that count as "UI cartoon emoji".
///
/// ADR 0005 §2: icons are 1.5px single-colour SVG; **zero cartoon emoji**,
/// and an occurrence fails the gate.
const EMOJI_RANGES: &[(u32, u32)] = &[
    (0x1F300, 0x1F5FF), // Misc symbols and pictographs
    (0x1F600, 0x1F64F), // Emoticons
    (0x1F680, 0x1F6FF), // Transport and map
    (0x1F900, 0x1F9FF), // Supplemental symbols and pictographs
    (0x1FA70, 0x1FAFF), // Symbols and pictographs extended-A
    (0x2600, 0x26FF),   // Miscellaneous symbols
    (0x2700, 0x27BF),   // Dingbats
    (0x2B00, 0x2BFF),   // Miscellaneous symbols and arrows
];

fn in_ranges(cp: u32, ranges: &[(u32, u32)]) -> bool {
    ranges.iter().any(|(lo, hi)| cp >= *lo && cp <= *hi)
}

/// Whether a character is a CJK character.
pub fn is_cjk(c: char) -> bool {
    in_ranges(c as u32, CJK_RANGES)
}

/// Whether a character is a UI cartoon emoji.
pub fn is_emoji(c: char) -> bool {
    in_ranges(c as u32, EMOJI_RANGES)
}

/// Whether a string contains at least one CJK character.
pub fn contains_cjk(text: &str) -> bool {
    text.chars().any(is_cjk)
}

/// The CJK characters present in a string, in order, with duplicates kept.
pub fn cjk_characters(text: &str) -> Vec<char> {
    text.chars().filter(|c| is_cjk(*c)).collect()
}

/// The emoji characters present in a string, in order, with duplicates kept.
pub fn emoji_characters(text: &str) -> Vec<char> {
    text.chars().filter(|c| is_emoji(*c)).collect()
}

/// One leak found by the guard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeakFinding {
    /// Where the leak was found, e.g. a file path or a logical source name.
    pub origin: String,
    /// The offending characters.
    pub characters: Vec<char>,
    /// The byte offset of the first offending character.
    pub byte_offset: usize,
}

/// The result of scanning one or more sources.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LeakReport {
    /// The CJK leaks found.
    pub cjk: Vec<LeakFinding>,
    /// The emoji leaks found.
    pub emoji: Vec<LeakFinding>,
}

impl LeakReport {
    /// Whether the scan found nothing at all.
    pub fn is_clean(&self) -> bool {
        self.cjk.is_empty() && self.emoji.is_empty()
    }

    /// The total number of findings.
    pub fn len(&self) -> usize {
        self.cjk.len() + self.emoji.len()
    }

    /// Whether the report is empty.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Merges another report into this one.
    pub fn merge(&mut self, other: LeakReport) {
        self.cjk.extend(other.cjk);
        self.emoji.extend(other.emoji);
    }
}

/// Alias for the leak report, for readability at call sites.
pub type Leaks = LeakReport;

/// Scans a single named source for CJK and emoji leaks.
///
/// `expect_cjk` marks a source that is *allowed* to contain CJK — the
/// `zh-Hans` locale file, for instance. Such a source is still scanned for
/// emoji, but not for CJK.
pub fn scan_source(origin: &str, text: &str, expect_cjk: bool) -> LeakReport {
    let mut report = LeakReport::default();
    let mut cjk_chars = Vec::new();
    let mut emoji_chars = Vec::new();
    let mut cjk_offset = None;
    let mut emoji_offset = None;
    for (offset, c) in text.char_indices() {
        if !expect_cjk && is_cjk(c) {
            cjk_chars.push(c);
            cjk_offset.get_or_insert(offset);
        }
        if is_emoji(c) {
            emoji_chars.push(c);
            emoji_offset.get_or_insert(offset);
        }
    }
    if !cjk_chars.is_empty() {
        report.cjk.push(LeakFinding {
            origin: origin.to_owned(),
            characters: cjk_chars,
            byte_offset: cjk_offset.unwrap_or(0),
        });
    }
    if !emoji_chars.is_empty() {
        report.emoji.push(LeakFinding {
            origin: origin.to_owned(),
            characters: emoji_chars,
            byte_offset: emoji_offset.unwrap_or(0),
        });
    }
    report
}

/// Scans many named sources.
///
/// `sources` is a list of `(origin, text, expect_cjk)` triples.
pub fn scan_all(sources: &[(&str, &str, bool)]) -> LeakReport {
    let mut report = LeakReport::default();
    for (origin, text, expect_cjk) in sources {
        report.merge(scan_source(origin, text, *expect_cjk));
    }
    report
}
