//! The typed payload union.

use std::collections::BTreeMap;

/// A JSON-like scalar.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq)]
pub enum Scalar {
    /// A boolean.
    Bool(bool),
    /// A signed integer.
    Int(i64),
    /// An unsigned integer.
    Uint(u64),
    /// A floating point number.
    Float(f64),
    /// A string.
    Str(String),
    /// Nothing.
    Null,
}

impl Scalar {
    /// The stable machine-readable type name.
    pub fn type_name(&self) -> &'static str {
        match self {
            Scalar::Bool(_) => "bool",
            Scalar::Int(_) => "int",
            Scalar::Uint(_) => "uint",
            Scalar::Float(_) => "float",
            Scalar::Str(_) => "string",
            Scalar::Null => "null",
        }
    }
}

/// A structured (map-like) payload.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", serde(transparent))]
pub struct Structure {
    /// The fields, kept in a deterministic order so that digests over them
    /// are reproducible (ADR 0018 §1 requires deterministic serialization).
    pub fields: BTreeMap<String, Scalar>,
}

impl Structure {
    /// Creates an empty structure.
    pub fn new() -> Self {
        Self {
            fields: BTreeMap::new(),
        }
    }

    /// Inserts a field.
    pub fn with(mut self, key: impl Into<String>, value: Scalar) -> Self {
        self.fields.insert(key.into(), value);
        self
    }
}

impl Default for Structure {
    fn default() -> Self {
        Self::new()
    }
}

/// A node in a topology fragment.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq)]
pub struct TopologyNode {
    /// Stable node id.
    pub id: String,
    /// Human-facing label.
    pub label: String,
}

/// An edge in a topology fragment.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq)]
pub struct TopologyEdge {
    /// Source node id.
    pub from: String,
    /// Target node id.
    pub to: String,
    /// Optional edge label.
    pub label: Option<String>,
}

/// A topology fragment: a slice of a graph.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq)]
pub struct TopologyFragment {
    /// The nodes.
    pub nodes: Vec<TopologyNode>,
    /// The edges.
    pub edges: Vec<TopologyEdge>,
}

/// A reference to a frame of a stream.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq)]
pub struct FrameRef {
    /// Stream identifier.
    pub stream_id: String,
    /// Frame index within the stream.
    pub frame_index: u64,
    /// Presentation timestamp in nanoseconds.
    pub pts_ns: u64,
}

/// The typed payload of a [`Sample`](crate::Sample).
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq)]
pub enum Payload {
    /// A single numeric measurement.
    Scalar(f64),
    /// A text body.
    Text(String),
    /// A structured body.
    #[cfg_attr(feature = "serde", serde(rename = "Struct"))]
    Structure(Structure),
    Series(Vec<(u64, f64)>),
    /// A topology slice.
    Topology(TopologyFragment),
    /// A video / screen frame.
    Frame(FrameRef),
    /// No payload (e.g. a pure timing or topology-only observation).
    Empty,
}

impl Payload {
    /// The stable machine-readable type name.
    pub fn type_name(&self) -> &'static str {
        match self {
            Payload::Scalar(_) => "scalar",
            Payload::Text(_) => "text",
            Payload::Series(_) => "series",
            Payload::Structure(_) => "structure",
            Payload::Topology(_) => "topology",
            Payload::Frame(_) => "frame",
            Payload::Empty => "empty",
        }
    }

    /// Whether this payload carries no information at all.
    pub fn is_empty(&self) -> bool {
        match self {
            Payload::Empty => true,
            Payload::Series(points) => points.is_empty(),
            Payload::Text(t) => t.is_empty(),
            Payload::Structure(s) => s.fields.is_empty(),
            Payload::Topology(t) => t.nodes.is_empty() && t.edges.is_empty(),
            Payload::Scalar(_) | Payload::Frame(_) => false,
        }
    }
}
