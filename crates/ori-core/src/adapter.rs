//! The adapter trait and the permission gateway.
//!
//! ADR 0007 §3: `ori-core` defines the `Observation` contract and the
//! adapter trait, and depends on **no driver at all**. A new data source
//! means writing an adapter, never touching presentation code.
//!
//! ADR 0007 §6: adapters are **read-only by default**. A write operation
//! must be explicitly enabled and carries its own approval marker, matching
//! the `critical` batch semantics of ADR 0003.

use std::collections::BTreeSet;

use ori_ir::Sample;

/// The capability of an adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Capability {
    /// Whether the adapter can perform write operations at all.
    ///
    /// This is the read-only-first switch of ADR 0007 §6: the vast majority
    /// of adapters are read-only, and the write path is opt-in.
    pub writes_enabled: bool,
    /// Whether the adapter can be reached from an AI channel.
    pub ai_reachable: bool,
}

impl Default for Capability {
    fn default() -> Self {
        Self {
            writes_enabled: false,
            ai_reachable: false,
        }
    }
}

/// The scope an operation needs.
///
/// Scopes are the coarse capability names the permission gateway checks.
/// The set is deliberately small and stable: it is part of the wire contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Scope {
    /// Read observations.
    Read,
    /// Read the source's own metadata.
    Describe,
    /// Perform a write against the source.
    Write,
    /// Issue a credential-scoped operation.
    Credential,
}

impl Scope {
    /// The stable machine-readable code.
    pub fn code(&self) -> &'static str {
        match self {
            Scope::Read => "read",
            Scope::Describe => "describe",
            Scope::Write => "write",
            Scope::Credential => "credential",
        }
    }
}

/// The set of scopes a caller holds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Permission {
    scopes: BTreeSet<Scope>,
}

impl Permission {
    /// Creates an empty permission set.
    pub fn none() -> Self {
        Self::default()
    }

    /// Creates a permission set from a list of scopes.
    pub fn of(scopes: impl IntoIterator<Item = Scope>) -> Self {
        Self {
            scopes: scopes.into_iter().collect(),
        }
    }

    /// Adds a scope.
    pub fn with(mut self, scope: Scope) -> Self {
        self.scopes.insert(scope);
        self
    }

    /// Whether the set holds a scope.
    pub fn has(&self, scope: Scope) -> bool {
        self.scopes.contains(&scope)
    }

    /// The scopes in the set.
    pub fn scopes(&self) -> &BTreeSet<Scope> {
        &self.scopes
    }
}

/// Why a request was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdapterError {
    /// The caller lacks a required scope.
    MissingScope {
        /// The scope that was missing.
        required: Scope,
    },
    /// The adapter does not support writes, or writes are not enabled.
    WritesDisabled,
    /// The write was not approved.
    NotApproved {
        /// The approval marker that was expected.
        expected: String,
    },
    /// The caller is not permitted to use this channel.
    ChannelNotPermitted,
}

impl AdapterError {
    /// The stable, machine-readable reason code.
    pub fn code(&self) -> &'static str {
        match self {
            AdapterError::MissingScope { .. } => "adapter_missing_scope",
            AdapterError::WritesDisabled => "adapter_writes_disabled",
            AdapterError::NotApproved { .. } => "adapter_not_approved",
            AdapterError::ChannelNotPermitted => "adapter_channel_not_permitted",
        }
    }
}

/// A request to write to a source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteRequest {
    /// The scope of the write.
    pub scope: Scope,
    /// The approval marker that authorises it.
    ///
    /// ADR 0003 §4: writes are declared `critical` in the script and shown to
    /// the human as a batch *before* execution. The marker is what proves
    /// that batch approval happened.
    pub approval: Option<String>,
    /// Whether the write came from an AI channel.
    pub from_ai_channel: bool,
}

impl WriteRequest {
    /// Creates a write request without an approval marker.
    pub fn new(scope: Scope) -> Self {
        Self {
            scope,
            approval: None,
            from_ai_channel: false,
        }
    }

    /// Attaches an approval marker.
    pub fn with_approval(mut self, approval: impl Into<String>) -> Self {
        self.approval = Some(approval.into());
        self
    }

    /// Marks the request as coming from the AI channel.
    pub fn from_ai(mut self) -> Self {
        self.from_ai_channel = true;
        self
    }
}

/// The permission gateway.
///
/// This is the single place where a request is checked. Every write goes
/// through it, and it **re-checks** rather than trusting the caller
/// (ADR 0019's single-entry discipline).
#[derive(Debug, Clone)]
pub struct PermissionGateway {
    capability: Capability,
}

impl PermissionGateway {
    /// Creates a gateway for an adapter with the given capability.
    pub fn new(capability: Capability) -> Self {
        Self { capability }
    }

    /// The adapter's capability.
    pub fn capability(&self) -> Capability {
        self.capability
    }

    /// Checks a request against a permission set.
    ///
    /// # Errors
    ///
    /// Returns [`AdapterError`] when the request must be refused. The checks
    /// are ordered so that the most specific reason wins.
    pub fn check(
        &self,
        permission: &Permission,
        request: &WriteRequest,
    ) -> Result<(), AdapterError> {
        // An AI-channel request may never carry the write scope, and never
        // claims to be human (ADR 0007 §6, ADR 0006 §3).
        if request.from_ai_channel {
            return Err(AdapterError::ChannelNotPermitted);
        }

        if !permission.has(request.scope) {
            return Err(AdapterError::MissingScope {
                required: request.scope,
            });
        }

        if request.scope == Scope::Write {
            if !self.capability.writes_enabled {
                return Err(AdapterError::WritesDisabled);
            }
            match &request.approval {
                None => {
                    return Err(AdapterError::NotApproved {
                        expected: "critical-batch-approval".to_owned(),
                    });
                }
                Some(marker) if marker.is_empty() => {
                    return Err(AdapterError::NotApproved {
                        expected: "critical-batch-approval".to_owned(),
                    });
                }
                Some(_) => {}
            }
        }

        Ok(())
    }
}

/// A source adapter.
///
/// The trait is **read-only first**: `observe` is the primary operation, and
/// `write` is gated behind [`Capability::writes_enabled`] and the
/// [`PermissionGateway`].
pub trait Adapter {
    /// The adapter's stable identifier.
    fn id(&self) -> &str;

    /// The adapter's capability.
    fn capability(&self) -> Capability;

    /// The gateway this adapter's writes go through.
    fn gateway(&self) -> &PermissionGateway;

    /// Collects observations from the source.
    ///
    /// # Errors
    ///
    /// Returns an error when the source cannot be read.
    fn observe(&self, permission: &Permission) -> Result<Vec<Sample>, AdapterError>;

    /// Performs a write against the source.
    ///
    /// # Errors
    ///
    /// Returns an error when the gateway refuses the request.
    fn write(
        &self,
        permission: &Permission,
        request: &WriteRequest,
    ) -> Result<(), AdapterError> {
        self.gateway().check(permission, request)?;
        Err(AdapterError::WritesDisabled)
    }
}
