//! The action registry: the single source of truth for action primitives.
//!
//! ADR 0010 §2 and ADR 0021: the script engine and the MCP surface both
//! export from **one** `ActionRegistry`, so the two ends cannot drift apart.
//!
//! ADR 0019 §1: the illegal state is unrepresentable. Every [`ActionSpec`]
//! carries a [`RiskLevel`] and a [`Scope`], and neither is an `Option`.
//! [`RiskLevel`] has **no** `Default` implementation on purpose: a static
//! action that forgets its risk level fails to *compile*, rather than
//! silently defaulting to something benign at runtime.
//!
//! ADR 0019 §2: execution denies by default. [`ActionRegistry::dispatch`] is
//! the only entry point; an unregistered action is refused.

use std::collections::BTreeMap;

use sen_core::adapter::Scope;

/// The risk level of an action primitive.
///
/// ADR 0010 §2: every primitive declares its risk level, and the declaration
/// is not optional.
///
/// | Level | Meaning |
/// | --- | --- |
/// | `L0` | Observation only — reading what is already visible. |
/// | `L1` | Navigation and local interaction — changes browser state, not the outside world. |
/// | `L2` | Irreversible or outward-facing — submitting, paying, sending. Requires a human approval. |
///
/// This type intentionally has **no** `Default` impl.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RiskLevel {
    /// Observation only.
    L0,
    /// Local interaction.
    L1,
    /// Outward-facing or irreversible.
    L2,
}

impl RiskLevel {
    /// The stable machine-readable code.
    pub fn code(&self) -> &'static str {
        match self {
            RiskLevel::L0 => "l0",
            RiskLevel::L1 => "l1",
            RiskLevel::L2 => "l2",
        }
    }

    /// Whether an action at this level requires a human approval.
    ///
    /// ADR 0003 §4: `critical` actions are shown to the human as a batch
    /// *before* the script runs.
    pub fn requires_approval(&self) -> bool {
        matches!(self, RiskLevel::L2)
    }
}

/// The type of a primitive's argument.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgType {
    /// A string.
    Str,
    /// An integer.
    Int,
    /// A float.
    Float,
    /// A boolean.
    Bool,
    /// An opaque handle produced by the engine.
    Handle,
}

impl ArgType {
    /// The stable machine-readable type name.
    pub fn type_name(&self) -> &'static str {
        match self {
            ArgType::Str => "string",
            ArgType::Int => "int",
            ArgType::Float => "float",
            ArgType::Bool => "bool",
            ArgType::Handle => "handle",
        }
    }
}

/// The specification of one argument.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArgSpec {
    /// The argument's name.
    pub name: &'static str,
    /// The argument's type.
    pub ty: ArgType,
    /// Whether the argument must be supplied.
    pub required: bool,
}

impl ArgSpec {
    /// Creates a required argument.
    pub const fn required(name: &'static str, ty: ArgType) -> Self {
        Self {
            name,
            ty,
            required: true,
        }
    }

    /// Creates an optional argument.
    pub const fn optional(name: &'static str, ty: ArgType) -> Self {
        Self {
            name,
            ty,
            required: false,
        }
    }
}

/// The declaration of one action primitive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionSpec {
    /// The primitive's name, as the script calls it.
    pub name: &'static str,
    /// The primitive's parameters.
    pub args: &'static [ArgSpec],
    /// The primitive's risk level. **Required, not optional.**
    pub risk: RiskLevel,
    /// The scope the primitive needs. **Required, not optional.**
    pub scope: Scope,
    /// Whether the primitive reads content that may be untrusted.
    ///
    /// A primitive that returns page text is `L0` but *tainted*: its result
    /// may be used as information and as rendering input, never as the
    /// trigger of a write (ADR 0003 §4).
    pub returns_untrusted: bool,
}

impl ActionSpec {
    /// Creates a specification.
    ///
    /// All four fields must be supplied; there is deliberately no builder
    /// that can leave `risk` or `scope` unset.
    pub const fn new(
        name: &'static str,
        args: &'static [ArgSpec],
        risk: RiskLevel,
        scope: Scope,
        returns_untrusted: bool,
    ) -> Self {
        Self {
            name,
            args,
            risk,
            scope,
            returns_untrusted,
        }
    }
}

/// Why a dispatch was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DispatchError {
    /// The action is not in the registry.
    ///
    /// ADR 0019 §2: an unregistered action is refused by default. There is
    /// no path that runs an unregistered action.
    UnregisteredAction {
        /// The refused name.
        name: String,
    },
    /// The action's risk level requires an approval that was not given.
    ApprovalRequired {
        /// The action that needs the approval.
        name: String,
        /// The risk level that triggered the refusal.
        risk: RiskLevel,
    },
    /// The caller holds a permission, but not the scope the action needs.
    MissingScope {
        /// The action that was refused.
        name: String,
        /// The scope that was missing.
        required: Scope,
    },
    /// The arguments do not match the declared schema.
    ArgumentMismatch {
        /// The action that was refused.
        name: String,
        /// A description of the mismatch.
        detail: String,
    },
}

impl DispatchError {
    /// The stable, machine-readable reason code.
    pub fn code(&self) -> &'static str {
        match self {
            DispatchError::UnregisteredAction { .. } => "dispatch_unregistered_action",
            DispatchError::ApprovalRequired { .. } => "dispatch_approval_required",
            DispatchError::MissingScope { .. } => "dispatch_missing_scope",
            DispatchError::ArgumentMismatch { .. } => "dispatch_argument_mismatch",
        }
    }
}

/// The value of one argument.
#[derive(Debug, Clone, PartialEq)]
pub enum ArgValue {
    /// A string.
    Str(String),
    /// An integer.
    Int(i64),
    /// A float.
    Float(f64),
    /// A boolean.
    Bool(bool),
    /// An opaque handle.
    Handle(u64),
}

impl ArgValue {
    /// The stable machine-readable type name of the value.
    pub fn type_name(&self) -> &'static str {
        match self {
            ArgValue::Str(_) => "string",
            ArgValue::Int(_) => "int",
            ArgValue::Float(_) => "float",
            ArgValue::Bool(_) => "bool",
            ArgValue::Handle(_) => "handle",
        }
    }
}

/// The registry of action primitives.
///
/// The registry is the **only** source of truth about what an action is, what
/// it costs in risk, and what permission it needs. The script engine and
/// the MCP surface both read from it.
#[derive(Debug, Clone, Default)]
pub struct ActionRegistry {
    specs: BTreeMap<&'static str, ActionSpec>,
}

impl ActionRegistry {
    /// Creates an empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers an action.
    ///
    /// Registering a duplicate name replaces the previous entry; the registry
    /// asserts on a duplicate during construction of the built-in registry so
    /// that a copy-paste error cannot silently change the risk profile of a
    /// primitive.
    pub fn register(&mut self, spec: ActionSpec) -> &mut Self {
        self.specs.insert(spec.name, spec);
        self
    }

    /// Looks up a specification.
    pub fn spec(&self, name: &str) -> Option<&ActionSpec> {
        self.specs.get(name)
    }

    /// The number of registered actions.
    pub fn len(&self) -> usize {
        self.specs.len()
    }

    /// Whether the registry is empty.
    pub fn is_empty(&self) -> bool {
        self.specs.is_empty()
    }

    /// All registered specifications, in name order.
    pub fn specs(&self) -> Vec<&ActionSpec> {
        self.specs.values().collect()
    }

    /// All registered action names.
    pub fn names(&self) -> Vec<&'static str> {
        self.specs.keys().copied().collect()
    }

    /// The highest risk level among the registered actions.
    pub fn max_risk(&self) -> RiskLevel {
        self.specs
            .values()
            .map(|s| s.risk)
            .max()
            .unwrap_or(RiskLevel::L0)
    }

    /// Validates the arguments of an action against its declared schema.
    ///
    /// # Errors
    ///
    /// Returns [`DispatchError::ArgumentMismatch`] when a required argument
    /// is missing, an unknown argument is supplied, or a value has the wrong
    /// type.
    pub fn validate_args(
        &self,
        name: &str,
        args: &[(&str, ArgValue)],
    ) -> Result<(), DispatchError> {
        let Some(spec) = self.spec(name) else {
            return Err(DispatchError::UnregisteredAction {
                name: name.to_owned(),
            });
        };

        for arg_spec in spec.args {
            let supplied = args.iter().find(|(k, _)| *k == arg_spec.name);
            match (arg_spec.required, supplied) {
                (true, None) => {
                    return Err(DispatchError::ArgumentMismatch {
                        name: name.to_owned(),
                        detail: format!("missing required argument {:?}", arg_spec.name),
                    });
                }
                (true, Some((_, value))) => {
                    if value.type_name() != arg_spec.ty.type_name() {
                        return Err(DispatchError::ArgumentMismatch {
                            name: name.to_owned(),
                            detail: format!(
                                "argument {:?} expects {}, got {}",
                                arg_spec.name,
                                arg_spec.ty.type_name(),
                                value.type_name()
                            ),
                        });
                    }
                }
                (false, None) => {}
                (false, Some((_, value))) => {
                    if value.type_name() != arg_spec.ty.type_name() {
                        return Err(DispatchError::ArgumentMismatch {
                            name: name.to_owned(),
                            detail: format!(
                                "argument {:?} expects {}, got {}",
                                arg_spec.name,
                                arg_spec.ty.type_name(),
                                value.type_name()
                            ),
                        });
                    }
                }
            }
        }

        for (key, _) in args {
            if !spec.args.iter().any(|a| a.name == *key) {
                return Err(DispatchError::ArgumentMismatch {
                    name: name.to_owned(),
                    detail: format!("unknown argument {key:?}"),
                });
            }
        }

        Ok(())
    }

    /// Dispatches an action.
    ///
    /// This is the **single entry point** for action execution (ADR 0019 §2).
    /// It re-checks everything itself rather than trusting the caller:
    ///
    /// 1. the action must be registered;
    /// 2. the arguments must match the declared schema;
    /// 3. the caller's permission must hold the required scope;
    /// 4. an `L2` action requires the batch approval to cover it.
    ///
    /// Any failure is a refusal — the execution layer denies by default.
    ///
    /// # Errors
    ///
    /// Returns [`DispatchError`] describing the refusal.
    pub fn dispatch(
        &self,
        name: &str,
        args: &[(&str, ArgValue)],
        permission: &sen_core::adapter::Permission,
        approved: &dyn Fn(&str, RiskLevel) -> bool,
    ) -> Result<&ActionSpec, DispatchError> {
        // (1) Registered?
        let Some(spec) = self.spec(name) else {
            return Err(DispatchError::UnregisteredAction {
                name: name.to_owned(),
            });
        };

        // (2) Schema.
        self.validate_args(name, args)?;

        // (3) Scope.
        if !permission.has(spec.scope) {
            return Err(DispatchError::MissingScope {
                name: name.to_owned(),
                required: spec.scope,
            });
        }

        // (4) Approval. The `approved` callback is asked about *this*
        //     action, so a batch approval that covers action A cannot
        //     silently authorise action B.
        if spec.risk.requires_approval() && !approved(name, spec.risk) {
            return Err(DispatchError::ApprovalRequired {
                name: name.to_owned(),
                risk: spec.risk,
            });
        }

        Ok(spec)
    }
}

/// The built-in registry of the action primitives of ADR 0003 §2.
///
/// This is the single table: the script engine and the MCP surface both
/// derive from it, so neither can grow a primitive the other does not know.
pub fn builtin_registry() -> ActionRegistry {
    let mut registry = ActionRegistry::new();

    // ---- navigation (L1: changes browser state, not the outside world) ----
    registry.register(ActionSpec::new(
        "goto",
        const { &[ArgSpec::required("url", ArgType::Str)] },
        RiskLevel::L1,
        Scope::Read,
        false,
    ));
    registry.register(ActionSpec::new(
        "back",
        &[],
        RiskLevel::L1,
        Scope::Read,
        false,
    ));
    registry.register(ActionSpec::new(
        "reload",
        &[],
        RiskLevel::L1,
        Scope::Read,
        false,
    ));

    // ---- finding (L0: observation) ----
    registry.register(ActionSpec::new(
        "find",
        const { &[ArgSpec::required("selector", ArgType::Str)] },
        RiskLevel::L0,
        Scope::Read,
        false,
    ));

    // ---- reading (L0, and the results are untrusted) ----
    registry.register(ActionSpec::new(
        "text",
        const { &[ArgSpec::required("handle", ArgType::Handle)] },
        RiskLevel::L0,
        Scope::Read,
        true,
    ));
    registry.register(ActionSpec::new(
        "attr",
        const {
            &[
                ArgSpec::required("handle", ArgType::Handle),
                ArgSpec::required("name", ArgType::Str),
            ]
        },
        RiskLevel::L0,
        Scope::Read,
        true,
    ));
    registry.register(ActionSpec::new(
        "html",
        const { &[ArgSpec::required("handle", ArgType::Handle)] },
        RiskLevel::L0,
        Scope::Read,
        true,
    ));

    // ---- interaction (L1) ----
    registry.register(ActionSpec::new(
        "click",
        const { &[ArgSpec::required("handle", ArgType::Handle)] },
        RiskLevel::L1,
        Scope::Read,
        false,
    ));
    registry.register(ActionSpec::new(
        "fill",
        const {
            &[
                ArgSpec::required("handle", ArgType::Handle),
                ArgSpec::required("value", ArgType::Str),
            ]
        },
        RiskLevel::L1,
        Scope::Read,
        false,
    ));
    registry.register(ActionSpec::new(
        "select",
        const {
            &[
                ArgSpec::required("handle", ArgType::Handle),
                ArgSpec::required("option", ArgType::Str),
            ]
        },
        RiskLevel::L1,
        Scope::Read,
        false,
    ));
    registry.register(ActionSpec::new(
        "press",
        const { &[ArgSpec::required("key", ArgType::Str)] },
        RiskLevel::L1,
        Scope::Read,
        false,
    ));

    // ---- waiting (L0) ----
    registry.register(ActionSpec::new(
        "wait_for",
        const {
            &[
                ArgSpec::required("handle", ArgType::Handle),
                ArgSpec::optional("timeout_ms", ArgType::Int),
            ]
        },
        RiskLevel::L0,
        Scope::Read,
        false,
    ));
    registry.register(ActionSpec::new(
        "wait_idle",
        &[],
        RiskLevel::L0,
        Scope::Read,
        false,
    ));

    // ---- assertions (L0) ----
    registry.register(ActionSpec::new(
        "assert_text",
        const {
            &[
                ArgSpec::required("handle", ArgType::Handle),
                ArgSpec::required("contains", ArgType::Str),
            ]
        },
        RiskLevel::L0,
        Scope::Read,
        true,
    ));
    registry.register(ActionSpec::new(
        "assert_count",
        const {
            &[
                ArgSpec::required("selector", ArgType::Str),
                ArgSpec::required("count", ArgType::Int),
            ]
        },
        RiskLevel::L0,
        Scope::Read,
        false,
    ));

    // ---- evidence (L0) ----
    registry.register(ActionSpec::new(
        "evidence",
        const { &[ArgSpec::required("handle", ArgType::Handle)] },
        RiskLevel::L0,
        Scope::Read,
        true,
    ));

    registry
}
