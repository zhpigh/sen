//! Input boundary for the Stage 1 JSON profile of the v1.2 Sample.

use sen_ir::{Modality, Sample, Trust};
use serde::Deserialize;

#[derive(Debug, PartialEq)]
pub enum Incoming {
    Observation(Sample),
    /// No payload, evidence text or action authority is retained.
    Protected,
    /// Retain the unfamiliar modality label, never its claimed authority.
    Unknown {
        modality: String,
        trust: Trust,
    },
}

/// Deliberately contains no input strings (including parser diagnostics).
#[derive(Debug, PartialEq, Eq)]
pub enum DecodeError {
    InvalidSample,
    ProtectedContent,
}

#[derive(Deserialize)]
struct Header {
    evidence: EvidenceHeader,
}

#[derive(Deserialize)]
struct EvidenceHeader {
    #[serde(default)]
    redacted: bool,
}

pub fn decode(bytes: &[u8]) -> Result<Incoming, DecodeError> {
    // Read the redaction flag before handling any unfamiliar modality. Deserialize
    // from the bytes (not Value) so duplicate evidence/flag fields are rejected.
    let header: Header = serde_json::from_slice(bytes).map_err(|_| DecodeError::InvalidSample)?;
    if header.evidence.redacted {
        #[derive(Deserialize)]
        struct Marker {
            payload: String,
            evidence: MarkerEvidence,
        }
        #[derive(Deserialize)]
        struct MarkerEvidence {
            excerpt: String,
        }
        let marker: Marker =
            serde_json::from_slice(bytes).map_err(|_| DecodeError::ProtectedContent)?;
        return if marker.evidence.excerpt.is_empty() && marker.payload == "Empty" {
            Ok(Incoming::Protected)
        } else {
            Err(DecodeError::ProtectedContent)
        };
    }
    #[derive(Deserialize)]
    struct Label {
        modality: String,
    }
    let Label { modality } =
        serde_json::from_slice(bytes).map_err(|_| DecodeError::InvalidSample)?;
    if serde_json::from_value::<Modality>(serde_json::Value::String(modality.clone())).is_err() {
        return Ok(Incoming::Unknown {
            modality,
            trust: Trust::UntrustedExternal,
        });
    }
    let sample: Sample = serde_json::from_slice(bytes).map_err(|_| DecodeError::InvalidSample)?;
    if sample.axes.dims.len() > 3 {
        return Err(DecodeError::InvalidSample);
    }
    Ok(Incoming::Observation(sample))
}
