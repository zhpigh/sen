//! Trust and actor provenance.

use std::time::Duration;

/// Whether a piece of information may be trusted as a source of instruction.
///
/// ADR 0007 §1: web-sourced text is *always* untrusted. ADR 0003 §4 extends
/// this to the script sandbox: untrusted text may inform and render, but may
/// never drive a write.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Trust {
    /// Produced by the local user or by a first-party, user-controlled source.
    TrustedUser,
    /// Produced by an external system: web pages, third-party APIs, remote
    /// exporters, model output.
    UntrustedExternal,
}

impl Trust {
    /// Whether this trust level allows the value to act as an instruction.
    ///
    /// This is the executable form of the taint rule: only
    /// [`Trust::TrustedUser`] may drive an action.
    pub fn may_instruct(&self) -> bool {
        matches!(self, Trust::TrustedUser)
    }

    /// The stable machine-readable code for this trust level.
    pub fn code(&self) -> &'static str {
        match self {
            Trust::TrustedUser => "trusted_user",
            Trust::UntrustedExternal => "untrusted_external",
        }
    }
}

/// The identity of whoever caused an action or produced an observation.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Actor {
    /// The local human operator.
    Human,
    /// An AI agent, identified by a stable id.
    Ai(String),
    /// A sensor or exporter, identified by a stable id.
    Sensor(String),
}

impl Actor {
    /// The stable machine-readable code for this actor.
    pub fn code(&self) -> &str {
        match self {
            Actor::Human => "human",
            Actor::Ai(id) => id,
            Actor::Sensor(id) => id,
        }
    }
}

/// The provenance of a sample or action.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActorProvenance {
    /// Who caused it.
    pub actor: Actor,
    /// Optional time-to-live. ADR 0021 §2: AI actions default to a bounded,
    /// revocable lifetime.
    pub ttl: Option<Duration>,
}

impl ActorProvenance {
    /// Creates provenance without a TTL.
    pub fn new(actor: Actor) -> Self {
        Self { actor, ttl: None }
    }

    /// Creates provenance with a TTL.
    pub fn with_ttl(actor: Actor, ttl: Duration) -> Self {
        Self {
            actor,
            ttl: Some(ttl),
        }
    }

    /// Whether this provenance came from the local human.
    pub fn is_human(&self) -> bool {
        matches!(self.actor, Actor::Human)
    }
}
