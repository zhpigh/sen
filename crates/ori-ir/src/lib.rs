//! `ori-ir` — the dimension-agnostic perception IR of `ori`.
//!
//! This crate is the **shared protocol standard** of the five-plane set
//! (`sen` → `emo` → `flx` → `mgo` → `ori`) and the single public contract
//! between `ori` and any other implementation of that contract.
//!
//! # What lives here
//!
//! Only *types* and *pure constants*:
//!
//! - [`Modality`] — the modality enumeration (classic media, the full human
//!   five senses, and the physical/embodied relations).
//! - [`Sample`] — the one and only observation shape the kernel emits.
//! - [`Axes`] / [`Axis`] — dimension descriptors; the kernel never interprets
//!   their physical meaning.
//! - [`TimeCoord`] / [`SourceCoord`] — the triple time coordinate.
//! - [`Trust`] / [`Actor`] / [`ActorProvenance`] — provenance.
//! - [`Evidence`] — the one-click-traceability anchor.
//! - [`Payload`] — the typed payload union.
//! - [`Modulation`] — the shared modulation instruction skeleton.
//! - [`CarrierCapability`] — a carrier's capability declaration.
//!
//! # What deliberately does not live here
//!
//! *No logic.* Validation, projection, merging, redaction and digesting all
//! live in `ori-core`. Keeping this crate logic-free is what makes it safe to
//! vendor into other repositories (ADR 0021 §4) and to export as a
//! cross-language schema.
//!
//! # Stability
//!
//! [`SCHEMA_VERSION`] is the version of the serialized protocol. Breaking
//! changes MUST bump the major component; consumers pin it.

pub mod axis;
pub mod evidence;
pub mod modality;
pub mod payload;
pub mod sample;
pub mod time;
pub mod trust;

pub use axis::{Axes, Axis, AxisUnit};
pub use evidence::{Evidence, ProjectionNotice, SourceLocator};
pub use modality::{CarrierCapability, FlavorProfile, Modality, Modulation, TextureHint};
pub use payload::{FrameRef, Payload, Scalar, Structure, TopologyEdge, TopologyFragment, TopologyNode};
pub use sample::Sample;
pub use time::{GlobalOrderKey, SourceCoord, TimeCoord};
pub use trust::{Actor, ActorId, ActorProvenance, Trust};

/// Version of the serialized protocol surface.
///
/// Breaking changes bump the major component. Non-breaking additions bump the
/// minor component. Patch is reserved for documentation-only fixes.
pub const SCHEMA_VERSION: &str = "1.0.0";

/// Identifier of the protocol itself, used by generated schema artifacts.
pub const PROTOCOL_ID: &str = "ori.ir";

/// Major version of [`SCHEMA_VERSION`], as an integer, for machine comparison.
pub const SCHEMA_VERSION_MAJOR: u32 = 1;

/// Minor version of [`SCHEMA_VERSION`], as an integer, for machine comparison.
pub const SCHEMA_VERSION_MINOR: u32 = 0;
