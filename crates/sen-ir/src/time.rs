//! Time coordinates: the triple coordinate and the per-source dispatch.
//!
//! ADR 0012 §2: every sample carries a triple time coordinate.
//!
//! ```text
//! TimeCoord {
//!     source_coord:   SourceCoord   // the source's own replay truth
//!     ingest_mono_ns: u64           // local monotonic receive order
//!     ingest_wall_ns: u64           // wall clock, display / cross-end only
//! }
//! ```
//!
//! Two rules the type system helps enforce:
//!
//! 1. The source’s own coordinate is **never** overwritten by local time
//!    (ADR 0012 §2.2). It lives in a separate field from the local clocks.
//! 2. The global ordering key is `(ingest_mono_ns, subject, source_seq)` —
//!    never the wall clock (ADR 0012 §3).

/// The source-native coordinate of one observation.
///
/// ADR 0012 §2 dispatches by source type rather than forcing one shape on
/// every source: Kafka has *no* time at all, only a logical position.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceCoord {
    /// Time-series database sample timestamp.
    Tsdb {
        /// The source’s own sample timestamp, in nanoseconds.
        sample_ts_ns: u64,
    },
    /// Message-queue logical position: partition and offset, no time.
    Offset {
        /// Partition index.
        partition: String,
        /// Offset within the partition.
        offset: u64,
    },
    /// Graph-database transaction and stream sequence.
    Stream {
        /// Transaction id.
        tx_id: u64,
        /// Stream sequence number.
        stream_seq: u64,
    },
    /// Key-value store millisecond timestamp.
    MsTs {
        /// Millisecond wall-clock timestamp.
        ms_ts: u64,
    },
    /// Operating-system exporter metric sample.
    Metric {
        /// Metric timestamp in nanoseconds.
        metric_ts_ns: u64,
        /// Host the metric came from.
        host: String,
        /// Metric name.
        metric: String,
    },
    /// Interval rather than an instantaneous measurement (audio VAD).
    Segment { start_ns: u64, end_ns: u64 },
    /// Anything else, kept as an opaque string.
    Generic {
        /// The opaque source-native coordinate.
        raw: String,
    },
}

impl SourceCoord {
    /// A short, stable, machine-readable discriminator for this coordinate kind.
    pub fn kind(&self) -> &'static str {
        match self {
            SourceCoord::Tsdb { .. } => "tsdb",
            SourceCoord::Offset { .. } => "offset",
            SourceCoord::Stream { .. } => "stream",
            SourceCoord::MsTs { .. } => "ms_ts",
            SourceCoord::Metric { .. } => "metric",
            SourceCoord::Segment { .. } => "segment",
            SourceCoord::Generic { .. } => "generic",
        }
    }

    /// The source-internal sequence number, when the source has one.
    ///
    /// This is the `source_seq` component of the global ordering key
    /// (ADR 0012 §3). Sources without a meaningful sequence (a wall-clock
    /// timestamp is not a sequence) return `None`.
    pub fn source_seq(&self) -> Option<u64> {
        match self {
            SourceCoord::Offset { offset, .. } => Some(*offset),
            SourceCoord::Stream { stream_seq, .. } => Some(*stream_seq),
            _ => None,
        }
    }

    /// The source-native wall-clock time in nanoseconds, when the source has one.
    ///
    /// `None` for sources that legitimately have no time (Kafka logical
    /// position). This is *never* substituted with local time.
    pub fn source_wall_ns(&self) -> Option<u64> {
        match self {
            SourceCoord::Tsdb { sample_ts_ns } => Some(*sample_ts_ns),
            SourceCoord::Offset { .. } => None,
            SourceCoord::Stream { .. } => None,
            SourceCoord::MsTs { ms_ts } => ms_ts.checked_mul(1_000_000),
            SourceCoord::Metric { metric_ts_ns, .. } => Some(*metric_ts_ns),
            SourceCoord::Segment { .. } | SourceCoord::Generic { .. } => None,
        }
    }
}

/// The triple time coordinate carried by every sample.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeCoord {
    /// The source’s own replay truth. Never overwritten by local time.
    pub source_coord: SourceCoord,
    /// Local monotonic receive order, in nanoseconds.
    pub ingest_mono_ns: u64,
    /// Local wall clock at ingest, in nanoseconds. Display and cross-end only.
    pub ingest_wall_ns: u64,
}

impl TimeCoord {
    /// Creates a time coordinate.
    pub fn new(source_coord: SourceCoord, ingest_mono_ns: u64, ingest_wall_ns: u64) -> Self {
        Self {
            source_coord,
            ingest_mono_ns,
            ingest_wall_ns,
        }
    }
}

/// The kernel-wide ordering key (ADR 0012 §3).
///
/// ```text
/// (ingest_mono_ns, subject, source_seq)
/// ```
///
/// The monotonic receive order is the primary component, which gives a
/// **strict total order** within one machine; `subject` and `source_seq`
/// break ties deterministically. The wall clock is never part of this key.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GlobalOrderKey {
    /// Local monotonic receive order.
    pub ingest_mono_ns: u64,
    /// The subject the sample belongs to.
    pub subject: String,
    /// The source-internal sequence number, when the source has one.
    pub source_seq: Option<u64>,
}

impl GlobalOrderKey {
    /// Builds the ordering key for a sample.
    pub fn of(subject: &str, time: &TimeCoord) -> Self {
        Self {
            ingest_mono_ns: time.ingest_mono_ns,
            subject: subject.to_owned(),
            source_seq: time.source_coord.source_seq(),
        }
    }
}
