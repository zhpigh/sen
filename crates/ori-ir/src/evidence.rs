//! Evidence anchors: one-click traceability.

use std::collections::BTreeMap;

/// Where a fact came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceLocator {
    /// A URL.
    Url {
        /// The (already redacted) URL.
        url: String,
    },
    /// A database table.
    Table {
        /// Database name.
        database: String,
        /// Table name.
        table: String,
    },
    /// A key in a key-value store.
    KeyValue {
        /// Store name.
        store: String,
        /// Key.
        key: String,
    },
    /// A log stream.
    Log {
        /// Log stream name.
        stream: String,
        /// Optional offset within the stream.
        offset: Option<u64>,
    },
    /// An operating-system exporter metric.
    OsMetric {
        /// Host.
        host: String,
        /// Metric name.
        metric: String,
    },
    /// A graph-database transaction.
    Graph {
        /// Transaction id.
        tx_id: u64,
    },
    /// A message-queue position.
    Queue {
        /// Partition.
        partition: i32,
        /// Offset.
        offset: i64,
    },
    /// An opaque locator.
    Opaque {
        /// The locator text.
        raw: String,
    },
}

impl SourceLocator {
    /// The stable machine-readable kind of this locator.
    pub fn kind(&self) -> &'static str {
        match self {
            SourceLocator::Url { .. } => "url",
            SourceLocator::Table { .. } => "table",
            SourceLocator::KeyValue { .. } => "key_value",
            SourceLocator::Log { .. } => "log",
            SourceLocator::OsMetric { .. } => "os_metric",
            SourceLocator::Graph { .. } => "graph",
            SourceLocator::Queue { .. } => "queue",
            SourceLocator::Opaque { .. } => "opaque",
        }
    }
}

/// A notice about information that a projection discarded.
///
/// ADR 0011 §3.1: a dimension-reducing projection **must** declare what it
/// dropped, and that declaration enters the evidence chain. ADR 0013 §6
/// classifies the loss so the UI can surface it honestly.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectionNotice {
    /// The dimension names that were dropped, in order.
    pub dropped_dims: Vec<String>,
    /// How the loss arose.
    pub kind: ProjectionLoss,
}

/// The kind of information loss a projection caused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectionLoss {
    /// Dimensions were dropped (ADR 0013 §6 (a)).
    DimensionDropped,
    /// The series was visibly downsampled (ADR 0013 §6 (b)).
    TimeDownsampled,
    /// Detail rows were merged into a statistic (ADR 0013 §6 (c)).
    NumericAggregated,
    /// Ordinary display-precision truncation (ADR 0013 §6 (d)) — not surfaced.
    PrecisionTruncated,
}

impl ProjectionLoss {
    /// The stable machine-readable code for this loss kind.
    pub fn code(&self) -> &'static str {
        match self {
            ProjectionLoss::DimensionDropped => "dimension_dropped",
            ProjectionLoss::TimeDownsampled => "time_downsampled",
            ProjectionLoss::NumericAggregated => "numeric_aggregated",
            ProjectionLoss::PrecisionTruncated => "precision_truncated",
        }
    }

    /// Whether this loss kind is surfaced in the UI.
    ///
    /// ADR 0013 §6 (d): ordinary precision truncation does **not** go on the
    /// wall — 95% of cards would carry a badge and it would degrade into noise.
    pub fn is_surfaced(&self) -> bool {
        !matches!(self, ProjectionLoss::PrecisionTruncated)
    }
}

/// The evidence anchor of a sample.
///
/// ADR 0007 §1: the anchor carries the source locator, an excerpt and the
/// timestamp, so that any conclusion can be traced back to its origin in one
/// click.
#[derive(Debug, Clone, PartialEq)]
pub struct Evidence {
    /// Where the fact came from.
    pub source_locator: SourceLocator,
    /// The excerpt of the original fact.
    pub excerpt: String,
    /// When the fact was observed.
    pub timestamp_ns: u64,
    /// Declared losses, if this sample is the output of a lossy projection.
    pub projection: Option<ProjectionNotice>,
    /// Whether this fact is a *projection* rather than an observation.
    ///
    /// ADR 0011 §4: a projected (推演) result must never be silently
    /// promoted to a fact; the marker is carried on the evidence chain.
    pub projected: bool,
}

impl Evidence {
    /// Creates an evidence anchor without projection metadata.
    pub fn new(source_locator: SourceLocator, excerpt: impl Into<String>, timestamp_ns: u64) -> Self {
        Self {
            source_locator,
            excerpt: excerpt.into(),
            timestamp_ns,
            projection: None,
            projected: false,
        }
    }

    /// Marks this evidence as the output of a lossy projection.
    pub fn with_projection(mut self, notice: ProjectionNotice) -> Self {
        self.projection = Some(notice);
        self
    }

    /// Marks this evidence as projected (not an observed fact).
    pub fn with_projected(mut self, projected: bool) -> Self {
        self.projected = projected;
        self
    }
}

/// Extra, deterministic key-value facts attached to an evidence anchor.
pub type EvidenceFacts = BTreeMap<String, String>;
