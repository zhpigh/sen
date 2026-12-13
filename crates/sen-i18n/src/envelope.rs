//! The machine / human dual-layer envelope.
//!
//! ADR 0005 §4: the backend and the daemon only ever pass **semantic codes**;
//! they never assemble a hard-coded Chinese (or any other) error sentence.
//! Business tests must never assert natural-language prose — they assert the
//! semantic code, and that two locales’ key sets have a symmetric difference
//! of zero. Prose edits then never turn a test red.
//!
//! The envelope makes that structure explicit: a fixed set of English-keyed
//! machine fields, and localised human fields beside them.

use std::collections::BTreeMap;

/// The machine layer: fixed English keys, locale-independent.
///
/// These field names are part of the wire contract. They are **not** prose
/// and are never localised.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MachineLayer {
    /// Whether the operation succeeded.
    pub ok: bool,
    /// The stable semantic code, e.g. `"notice_reason_code"`.
    pub code: String,
    /// The step identifier within a batch.
    pub step_id: Option<String>,
    /// Whether the caller may retry.
    pub retryable: bool,
    /// Deterministic machine-readable facts about the outcome.
    pub facts: BTreeMap<String, String>,
    /// The locale the human layer was rendered in.
    pub active_locale: String,
}

impl MachineLayer {
    /// Creates a machine layer for a successful outcome.
    pub fn ok(code: impl Into<String>, locale: impl Into<String>) -> Self {
        Self {
            ok: true,
            code: code.into(),
            step_id: None,
            retryable: false,
            facts: BTreeMap::new(),
            active_locale: locale.into(),
        }
    }

    /// Creates a machine layer for a failed outcome.
    pub fn err(code: impl Into<String>, locale: impl Into<String>) -> Self {
        Self {
            ok: false,
            code: code.into(),
            step_id: None,
            retryable: false,
            facts: BTreeMap::new(),
            active_locale: locale.into(),
        }
    }

    /// Attaches a step id.
    pub fn with_step(mut self, step_id: impl Into<String>) -> Self {
        self.step_id = Some(step_id.into());
        self
    }

    /// Marks the outcome as retryable.
    pub fn with_retryable(mut self, retryable: bool) -> Self {
        self.retryable = retryable;
        self
    }

    /// Attaches a machine fact.
    pub fn with_fact(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.facts.insert(key.into(), value.into());
        self
    }
}

/// A full outcome: the machine layer plus the localised human layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Envelope {
    /// The locale-independent machine facts.
    pub machine: MachineLayer,
    /// The localised human-facing sentence.
    pub message: String,
    /// The localised human-facing suggested next action.
    pub next_action: Option<String>,
}

impl Envelope {
    /// Builds an envelope from its two layers.
    pub fn new(machine: MachineLayer, message: impl Into<String>) -> Self {
        Self {
            machine,
            message: message.into(),
            next_action: None,
        }
    }

    /// Attaches the localised next action.
    pub fn with_next_action(mut self, next_action: impl Into<String>) -> Self {
        self.next_action = Some(next_action.into());
        self
    }

    /// The semantic code of this outcome.
    pub fn code(&self) -> &str {
        &self.machine.code
    }

    /// Whether the outcome was successful.
    pub fn is_ok(&self) -> bool {
        self.machine.ok
    }
}

/// The outcome of an operation, before it is rendered into an [`Envelope`].
///
/// A code plus the locale-independent facts. Rendering it into a human
/// sentence is the presentation layer’s job — which is exactly why the
/// backend can carry codes without carrying prose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// The machine layer.
    pub machine: MachineLayer,
}

impl Outcome {
    /// Creates an outcome from a machine layer.
    pub fn new(machine: MachineLayer) -> Self {
        Self { machine }
    }

    /// Renders this outcome into an envelope using a message lookup.
    ///
    /// `lookup` receives the semantic code and the locale and returns the
    /// localised message. When the lookup fails, the envelope still carries
    /// the machine layer intact — the human layer degrades, the machine layer
    /// never does.
    pub fn render<F>(&self, lookup: F) -> Envelope
    where
        F: Fn(&str, &str) -> Option<String>,
    {
        let message = lookup(&self.machine.code, &self.machine.active_locale)
            .unwrap_or_else(|| self.machine.code.clone());
        Envelope::new(self.machine.clone(), message)
    }
}
