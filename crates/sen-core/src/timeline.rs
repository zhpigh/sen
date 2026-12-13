//! The unified timeline.
//!
//! ADR 0007 §2 and ADR 0012 §3: the kernel has exactly one ordering key,
//! `(ingest_mono_ns, subject, source_seq)`, and every source is aligned onto
//! it by nanosecond. The wall clock is never the ordering key — ADR 0012 is
//! explicit that a remote timestamp must never overwrite the local axis.
//!
//! [`merge_sorted`] is a **pure function**: merging the same inputs always
//! yields the same output, which is what makes replay reproducible and
//! auditable.

use std::cmp::Ordering;

use sen_ir::{GlobalOrderKey, Sample, TimeCoord};

/// One entry on the unified timeline.
#[derive(Debug, Clone, PartialEq)]
pub struct TimelineEntry {
    /// The subject the sample belongs to.
    pub subject: String,
    /// The global ordering key.
    pub order: GlobalOrderKey,
    /// The sample itself.
    pub sample: Sample,
}

impl TimelineEntry {
    /// Wraps a sample into a timeline entry, deriving its ordering key.
    pub fn of(sample: Sample) -> Self {
        let order = GlobalOrderKey::of(&sample.subject, &sample.time);
        Self {
            subject: sample.subject.clone(),
            order,
            sample,
        }
    }
}

/// Compares two timeline entries by the global ordering key.
///
/// The comparison is a **total order**: `subject` and `source_seq` break
/// ties deterministically, so the merge result never depends on the input
/// order of equal-keyed entries.
pub fn compare_entries(a: &TimelineEntry, b: &TimelineEntry) -> Ordering {
    a.order.cmp(&b.order)
}

/// Merges several sorted timelines into one sorted timeline.
///
/// Each input must already be sorted by [`compare_entries`]; the function
/// does not re-sort them, which keeps the cost linear in the total length.
/// Duplicate keys are preserved — deduplication is a policy decision of the
/// caller, not of the merge.
///
/// # Panics
///
/// Panics if any input is not sorted, because a silently wrong merge would
/// corrupt the replay order that this whole design exists to guarantee.
pub fn merge_sorted(inputs: &[Vec<TimelineEntry>]) -> Vec<TimelineEntry> {
    for input in inputs {
        assert!(
            input
                .windows(2)
                .all(|w| compare_entries(&w[0], &w[1]) != Ordering::Greater),
            "merge_sorted requires every input to be sorted by the global ordering key"
        );
    }

    let mut out = Vec::with_capacity(inputs.iter().map(Vec::len).sum());
    let mut cursors: Vec<usize> = vec![0; inputs.len()];

    loop {
        // Pick the smallest head among the inputs that still have elements.
        let mut best: Option<(usize, &TimelineEntry)> = None;
        for (idx, input) in inputs.iter().enumerate() {
            let Some(&cursor) = cursors.get(idx) else {
                continue;
            };
            let Some(entry) = input.get(cursor) else {
                continue;
            };
            match best {
                None => best = Some((idx, entry)),
                Some((_, current)) if compare_entries(entry, current) == Ordering::Less => {
                    best = Some((idx, entry));
                }
                _ => {}
            }
        }

        let Some((idx, entry)) = best else {
            break;
        };
        out.push(entry.clone());
        cursors[idx] += 1;
    }

    out
}

/// The nanosecond offset between a source's wall clock and the local wall
/// clock, per source (ADR 0012 §2.3).
///
/// The skew is recorded **independently** and never modifies the original
/// `source_coord`. It exists only to align sources for display and for replay
/// correction, and any corrected value must be labelled as corrected on the
/// evidence chain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockSkew {
    /// The source this skew belongs to.
    pub source_id: String,
    /// The offset in nanoseconds: `source_wall - local_wall`.
    pub offset_ns: i64,
}

impl ClockSkew {
    /// Creates a skew record.
    pub fn new(source_id: impl Into<String>, offset_ns: i64) -> Self {
        Self {
            source_id: source_id.into(),
            offset_ns,
        }
    }

    /// Applies the skew to a source wall-clock timestamp.
    ///
    /// Returns `None` when the arithmetic overflows, rather than wrapping.
    pub fn corrected_wall_ns(&self, source_wall_ns: u64) -> Option<u64> {
        let corrected = (source_wall_ns as i128) + (self.offset_ns as i128);
        u64::try_from(corrected).ok()
    }
}

/// Builds the cross-source display timestamp for a sample.
///
/// The result is the source's wall clock corrected by its skew. It is a
/// **display** value: it never enters the ordering key and never rewrites the
/// `source_coord`.
pub fn display_wall_ns(time: &TimeCoord, skew: Option<&ClockSkew>) -> Option<u64> {
    let source_wall = time.source_coord.source_wall_ns()?;
    match skew {
        Some(s) => s.corrected_wall_ns(source_wall),
        None => Some(source_wall),
    }
}
