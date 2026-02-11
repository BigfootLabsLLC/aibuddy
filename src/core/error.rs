use thiserror::Error;

use super::ticket::TicketState;

#[derive(Debug, Error)]
pub enum TicketError {
    #[error("invalid transition from {from:?} to {to:?}")]
    InvalidTransition {
        from: TicketState,
        to: TicketState,
    },

    #[error("ticket {0} not found")]
    NotFound(i64),

    #[error("ticket {0} is blocked by unresolved dependencies")]
    DependencyBlocked(i64),

    #[error("reason is required when transitioning to failed")]
    ReasonRequired,

    #[error("ticket {0} requires validation before it can be marked done (transition to verified first)")]
    ValidationRequired(i64),

    #[error("reason is required when rejecting a ticket (review → claimed)")]
    RejectionReasonRequired,

    #[error("context violation: {0}")]
    ContextImmutable(String),

    #[error("maximum nesting depth of {0} exceeded")]
    MaxDepthExceeded(usize),

    #[error("cannot add self-dependency on ticket {0}")]
    SelfDependency(i64),

    #[error("dependency cycle detected")]
    DependencyCycle,

    #[error("ticket {0} is already claimed by '{1}'")]
    AlreadyClaimed(i64, String),

    #[error("ticket {0} is not claimed")]
    NotClaimed(i64),

    #[error("ticket {0} has children and cannot be deleted")]
    HasChildren(i64),

    #[error("project {0} not found")]
    ProjectNotFound(i64),

    #[error("project '{0}' not found")]
    ProjectNameNotFound(String),

    #[error("storage error: {0}")]
    Storage(#[from] rusqlite::Error),
}

impl TicketError {
    pub fn error_code(&self) -> &'static str {
        match self {
            TicketError::InvalidTransition { .. } => "invalid_transition",
            TicketError::NotFound(_) => "not_found",
            TicketError::DependencyBlocked(_) => "dependency_blocked",
            TicketError::ReasonRequired => "reason_required",
            TicketError::ValidationRequired(_) => "validation_required",
            TicketError::RejectionReasonRequired => "rejection_reason_required",
            TicketError::ContextImmutable(_) => "context_immutable",
            TicketError::MaxDepthExceeded(_) => "max_depth_exceeded",
            TicketError::SelfDependency(_) => "self_dependency",
            TicketError::DependencyCycle => "dependency_cycle",
            TicketError::AlreadyClaimed(_, _) => "already_claimed",
            TicketError::NotClaimed(_) => "not_claimed",
            TicketError::HasChildren(_) => "has_children",
            TicketError::ProjectNotFound(_) => "project_not_found",
            TicketError::ProjectNameNotFound(_) => "project_not_found",
            TicketError::Storage(_) => "storage_error",
        }
    }
}
