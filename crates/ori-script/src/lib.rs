//! `ori-script` — the sandboxed script engine (ADR 0003).
//!
//! # The three guardrails of ADR 0019
//!
//! This crate is deliberately built around them:
//!
//! 1. **The type system cannot express an illegal state.**
//!    [`ActionRegistry`] requires a [`RiskLevel`] and a [`Scope`] for every
//!    action; [`RiskLevel`] deliberately has **no** `Default` implementation,
//!    so a static action that forgets its risk level does not compile.
//! 2. **The execution layer denies by default.**
//!    Every action goes through the single entry point
//!    [`ActionRegistry::dispatch`]. An unregistered action, or one without a
//!    valid risk level, is refused. There is no back door that runs an
//!    action without passing through the registry.
//! 3. **Every guardrail has a negative-control test.**
//!    The escape suite in `tests/sandbox_escape_suite.rs` feeds malicious
//!    scripts and asserts that **100 %** of them fail closed.
//!
//! # Batch semantics
//!
//! One script is one batch is one approval is one replay unit (ADR 0003 §1).
//! The executor authorises **once** and then runs every action to
//! completion, without asking again in the middle. Every action lands in an
//! [`ActionLog`](crate::log::ActionLog), which is a replayable trace.

pub mod action;
pub mod budget;
pub mod engine;
pub mod log;
pub mod sandbox;

pub use action::{
    ActionRegistry, ActionSpec, ArgSpec, ArgType, DispatchError, RiskLevel, builtin_registry,
};
pub use budget::{Budget, BudgetError, MemoryBudget};
pub use engine::{BatchApproval, ExecutionOutcome, ScriptExecutor};
pub use log::{ActionLog, ActionRecord, LogEntry};
pub use sandbox::{SandboxError, SandboxLimits};
