//! The one and only observation shape.

use crate::axis::Axes;
use crate::evidence::Evidence;
use crate::modality::Modality;
use crate::payload::Payload;
use crate::time::TimeCoord;
use crate::trust::{ActorProvenance, Trust};

/// The universal observation shape of `sen`.
///
/// ADR 0011 §1 and ADR 0021 §2. Every adapter — database, Redis, object
/// store, graph database, time series, message queue, OS exporter, file,
/// web page — emits **only** this structure. The presentation layer knows
/// `Sample` and nothing else; adding a new data source means writing an
/// adapter, never touching presentation code (ADR 0007 §1).
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    /// Entity identifier (table / key / bucket / node / process / service).
    pub subject: String,
    /// Dimension descriptors. The kernel never interprets their meaning.
    pub axes: Axes,
    /// Position on the unified time coordinate.
    pub time: TimeCoord,
    /// The kind of signal carried.
    pub modality: Modality,
    /// The typed payload.
    pub payload: Payload,
    /// The evidence anchor.
    pub evidence: Evidence,
    /// Whether the payload may be trusted as an instruction.
    pub trust: Trust,
    /// Who produced it.
    pub actor: ActorProvenance,
}

impl Sample {
    /// Creates a sample.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        subject: impl Into<String>,
        axes: Axes,
        time: TimeCoord,
        modality: Modality,
        payload: Payload,
        evidence: Evidence,
        trust: Trust,
        actor: ActorProvenance,
    ) -> Self {
        Self {
            subject: subject.into(),
            axes,
            time,
            modality,
            payload,
            evidence,
            trust,
            actor,
        }
    }

    /// Whether this sample may act as an instruction.
    ///
    /// The taint rule of ADR 0003 §4 and ADR 0007 §1: external text is
    /// information, never an instruction.
    pub fn may_instruct(&self) -> bool {
        self.trust.may_instruct() && self.evidence.projected == false
    }
}
