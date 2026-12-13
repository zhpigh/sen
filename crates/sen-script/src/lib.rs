//! `sen-script` — the sandboxed script engine (ADR 0003).
//!
//! Stage 1 includes the action registry only. The ADR 0003 executor,
//! sandbox, budgets and replay log are not implemented in this snapshot.

pub mod action;

pub use action::{
    ActionRegistry, ActionSpec, ArgSpec, ArgType, DispatchError, RiskLevel, builtin_registry,
};
