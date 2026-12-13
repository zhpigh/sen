//! Modality enumeration, modulation instructions and carrier capabilities.
//!
//! ADR 0014 §1 splits modalities into two classes:
//!
//! - **sensory channels** — `Visual`, `Auditory`, `Haptic`, `Olfactory`,
//!   `Gustatory`;
//! - **physical / embodied relations** — `Distance`, `WeightForce`,
//!   `Proprioceptive`.
//!
//! ADR 0021 adds the classic media kinds (`Text`, `Image`, `Video`, `File`,
//! `Action`) and introduces [`Modality::WeightForce`] as a peer of
//! [`Modality::Distance`] and [`Modality::Proprioceptive`] — the three describe
//! different physical quantities and are never merged.

use crate::axis::Axis;

/// The kind of signal a [`Sample`](crate::Sample) or a [`Modulation`] carries.
///
/// ADR 0021 §2 defines the final enumeration.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Modality {
    // ---- classic media and interaction ----
    /// Plain text.
    Text,
    /// A still image.
    Image,
    /// A video stream.
    Video,
    /// A file reference.
    File,
    /// An action record (ADR 0003 action primitives).
    Action,

    // ---- the full human five senses ----
    /// Vision.
    Visual,
    /// Hearing.
    Auditory,
    /// Touch.
    Haptic,
    /// Smell.
    Olfactory,
    /// Taste.
    Gustatory,

    // ---- physical and embodied relations ----
    /// Physical spatial distance / three-dimensional bearing.
    Distance,
    /// Weight and pressure.
    WeightForce,
    /// Gravity, balance, posture.
    Proprioceptive,
}

impl Modality {
    /// All modalities, in declaration order.
    pub const ALL: [Modality; 13] = [
        Modality::Text,
        Modality::Image,
        Modality::Video,
        Modality::File,
        Modality::Action,
        Modality::Visual,
        Modality::Auditory,
        Modality::Haptic,
        Modality::Olfactory,
        Modality::Gustatory,
        Modality::Distance,
        Modality::WeightForce,
        Modality::Proprioceptive,
    ];

    /// Whether this modality is one of the human five senses.
    ///
    /// ADR 0014 §1: the physical/embodied modalities are deliberately *not*
    /// part of the five senses — they describe the carrier’s own physical
    /// relation to the environment rather than what it perceives.
    pub fn is_sensory(&self) -> bool {
        matches!(
            self,
            Modality::Visual
                | Modality::Auditory
                | Modality::Haptic
                | Modality::Olfactory
                | Modality::Gustatory
        )
    }

    /// Whether this modality describes a physical/embodied relation.
    pub fn is_physical(&self) -> bool {
        matches!(
            self,
            Modality::Distance | Modality::WeightForce | Modality::Proprioceptive
        )
    }

    /// Whether this modality is one of the classic media kinds.
    pub fn is_media(&self) -> bool {
        matches!(
            self,
            Modality::Text | Modality::Image | Modality::Video | Modality::File | Modality::Action
        )
    }

    /// The stable machine-readable identifier of this modality.
    ///
    /// This is a **code**, never a human-readable sentence: ADR 0005 §4
    /// forbids the backend from emitting hard-coded prose.
    pub fn code(&self) -> &'static str {
        match self {
            Modality::Text => "text",
            Modality::Image => "image",
            Modality::Video => "video",
            Modality::File => "file",
            Modality::Action => "action",
            Modality::Visual => "visual",
            Modality::Auditory => "auditory",
            Modality::Haptic => "haptic",
            Modality::Olfactory => "olfactory",
            Modality::Gustatory => "gustatory",
            Modality::Distance => "distance",
            Modality::WeightForce => "weight_force",
            Modality::Proprioceptive => "proprioceptive",
        }
    }
}

/// The gustatory flavour axes (ADR 0014 §3).
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlavorProfile {
    /// Sweetness, 0.0..=1.0.
    pub sweet: f32,
    /// Sourness, 0.0..=1.0.
    pub sour: f32,
    /// Bitterness, 0.0..=1.0.
    pub bitter: f32,
    /// Saltiness, 0.0..=1.0.
    pub salty: f32,
    /// Umami, 0.0..=1.0.
    pub umami: f32,
    /// Astringency, 0.0..=1.0.
    pub astringent: f32,
}

impl FlavorProfile {
    /// A neutral profile with every dimension at zero.
    pub const NEUTRAL: FlavorProfile = FlavorProfile {
        sweet: 0.0,
        sour: 0.0,
        bitter: 0.0,
        salty: 0.0,
        umami: 0.0,
        astringent: 0.0,
    };
}

/// The physical texture of a gustatory stimulus (ADR 0014 §3).
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextureHint {
    /// Liquid.
    Liquid,
    /// Solid.
    Solid,
    /// Granular.
    Granular,
    /// Unspecified.
    Unspecified,
}

/// A modulation instruction: the shared skeleton every modality driver emits.
///
/// ADR 0014 §2: all modality drivers share one skeleton (intensity /
/// direction / duration / spatial position); the modality-specific parameters
/// live in [`Modulation::params`].
///
/// ADR 0014 §3: `Gustatory` carries a full semantic definition even though no
/// gustatory hardware exists yet — the channel is defined, validated, and
/// produces **no output** unless a driver is registered.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq)]
pub struct Modulation {
    /// Which modality this instruction targets.
    pub modality: Modality,
    /// Intensity, 0.0..=1.0.
    pub magnitude: f32,
    /// Direction / spatial position (haptic point, olfactory spread, robot force).
    pub direction: Option<Axis>,
    /// How long the instruction lasts.
    pub duration: std::time::Duration,
    /// Modality-specific parameters.
    pub params: BTreeMapAlias,
}

/// Stable, ordered map of scalar parameters.
///
/// `std::collections::BTreeMap` is aliased here so the type appears once in
/// the public API and can be swapped without churning call sites.
pub type BTreeMapAlias = std::collections::BTreeMap<String, f64>;

impl Modulation {
    /// Creates a modulation with no parameters.
    pub fn new(modality: Modality, magnitude: f32, duration: std::time::Duration) -> Self {
        Self {
            modality,
            magnitude,
            direction: None,
            duration,
            params: BTreeMapAlias::new(),
        }
    }

    /// Attaches a direction / spatial position.
    pub fn with_direction(mut self, direction: Axis) -> Self {
        self.direction = Some(direction);
        self
    }

    /// Attaches a scalar parameter.
    pub fn with_param(mut self, key: impl Into<String>, value: f64) -> Self {
        self.params.insert(key.into(), value);
        self
    }
}

/// What a carrier is able to present.
///
/// ADR 0011 §5: projectors select a feasible projection from the carrier’s
/// capability declaration rather than hard-coding one.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq)]
pub struct CarrierCapability {
    /// Maximum number of dimensions the carrier can present.
    pub max_dims: u8,
    /// Whether the carrier can present true 3D.
    pub spatial: bool,
    /// Whether the carrier can present sound.
    pub audio: bool,
    /// Whether the carrier can present haptics.
    pub haptics: bool,
    /// Whether the carrier can present smell.
    pub olfactory: bool,
    /// Whether the carrier can present taste.
    pub gustatory: bool,
    /// Whether the carrier can present weight / pressure.
    pub weight_force: bool,
    /// Whether the carrier can report gravity, balance and posture.
    pub proprioceptive: bool,
    /// Whether the carrier can present a physical distance field.
    pub distance: bool,
}

impl Default for CarrierCapability {
    fn default() -> Self {
        Self {
            max_dims: 2,
            spatial: false,
            audio: false,
            haptics: false,
            olfactory: false,
            gustatory: false,
            weight_force: false,
            proprioceptive: false,
            distance: false,
        }
    }
}

impl CarrierCapability {
    /// Whether the carrier has a driver registered for `modality`.
    ///
    /// ADR 0014 §3: with no gustatory driver registered, the gustatory channel
    /// produces no output — the capability declaration, not a placeholder,
    /// decides what is emitted.
    pub fn supports(&self, modality: Modality) -> bool {
        match modality {
            Modality::Text
            | Modality::Image
            | Modality::Video
            | Modality::File
            | Modality::Action => true,
            Modality::Visual => true,
            Modality::Auditory => self.audio,
            Modality::Haptic => self.haptics,
            Modality::Olfactory => self.olfactory,
            Modality::Gustatory => self.gustatory,
            Modality::WeightForce => self.weight_force,
            Modality::Proprioceptive => self.proprioceptive,
            Modality::Distance => self.distance,
        }
    }
}
