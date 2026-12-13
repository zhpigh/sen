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
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceCoord {
    /// Time-series database sample timestamp.
    Tsdb {
        /// The source’s own sample timestamp, in nanoseconds.
        sample_ts_ns: u64,
    },
    /// Message-queue logical position: partition and offset, no time.
    Kafka {
        /// Partition index.
        partition: i32,
        /// Offset within the partition.
        offset: i64,
    },
    /// Graph-database transaction and stream sequence.
    Bolt {
        /// Transaction id.
        tx_id: u64,
        /// Stream sequence number.
        stream_seq: u64,
    },
    /// Key-value store millisecond timestamp.
    Redis {
        /// Millisecond wall-clock timestamp.
        ms_ts: u64,
    },
    /// Operating-system exporter metric sample.
    Os {
        /// Metric timestamp in nanoseconds.
        metric_ts_ns: u64,
        /// Host the metric came from.
        host: String,
        /// Metric name.
        metric: String,
    },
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
            SourceCoord::Kafka { .. } => "kafka",
            SourceCoord::Bolt { .. } => "bolt",
            SourceCoord::Redis { .. } => "redis",
            SourceCoord::Os { .. } => "os",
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
            SourceCoord::Tsdb { sample_ts_ns } => Some(*sample_ts_ns),
            SourceCoord::Kafka { partition, offset } => {
                // The pair (partition, offset) is the position; the offset is
                // the sequence within the partition. Negative offsets are
                // invalid and must not silently become a huge u64.
                u64::try_from(*offset).ok()
            }
            SourceCoord::Bolt { stream_seq, .. } => Some(*stream_seq),
            SourceCoord::Redis { ms_ts } => Some(*ms_ts),
            SourceCoord::Os { metric_ts_ns, .. } => Some(*metric_ts_ns),
            SourceCoord::Generic { .. } => None,
        }
    }

    /// The source-native wall-clock time in nanoseconds, when the source has one.
    ///
    /// `None` for sources that legitimately have no time (Kafka logical
    /// position). This is *never* substituted with local time.
    pub fn source_wall_ns(&self) -> Option<u64> {
        match self {
            SourceCoord::Tsdb { sample_ts_ns } => Some(*sample_ts_ns),
            SourceCoord::Kafka { .. } => None,
            SourceCoord::Bolt { .. } => None,
            SourceCoord::Redis { ms_ts } => ms_ts.checked_mul(1_000_000),
            SourceCoord::Os { metric_ts_ns, .. } => Some(*metric_ts_ns),
            SourceCoord::Generic { .. } => None,
        }
    }
}

/// The triple time coordinate carried by every sample.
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
