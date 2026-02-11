use super::comment::Comment;
use super::error::TicketError;
use super::history::{HistoryEvent, NewHistoryEvent};
use super::project::{NewProject, Project};
use super::state_machine::can_transition;
use super::ticket::{NewTicket, Ticket, TicketContext, TicketFilter, TicketLink, TicketState};
use crate::storage::Storage;

pub struct TicketService<S: Storage> {
    storage: S,
}

impl<S: Storage> TicketService<S> {
    pub fn new(storage: S) -> Self {
        Self { storage }
    }

    const MAX_DEPTH: usize = 5;

    pub fn create_ticket(&self, new_ticket: NewTicket) -> Result<Ticket, TicketError> {
        // Validate parent exists and depth limit
        if let Some(parent_id) = new_ticket.parent_id {
            self.storage.get_ticket(parent_id)?;
            let depth = self.get_depth(parent_id)?;
            if depth >= Self::MAX_DEPTH {
                return Err(TicketError::MaxDepthExceeded(Self::MAX_DEPTH));
            }
        }
        let ticket = self.storage.create_ticket(new_ticket)?;
        self.storage.append_history(NewHistoryEvent {
            ticket_id: ticket.id,
            event_type: "created".into(),
            agent_id: Some(ticket.creator.clone()),
            from_state: None,
            to_state: Some(ticket.state.as_str().into()),
            reason: None,
            data: None,
        })?;
        Ok(ticket)
    }

    pub fn update_ticket(
        &self,
        id: i64,
        title: Option<&str>,
        description: Option<&str>,
        priority: Option<&str>,
        ticket_type: Option<&str>,
        agent: &str,
    ) -> Result<Ticket, TicketError> {
        self.storage.get_ticket(id)?; // verify exists
        let ticket = self.storage.update_ticket_fields(id, title, description, priority, ticket_type)?;
        self.storage.append_history(NewHistoryEvent {
            ticket_id: id,
            event_type: "updated".into(),
            agent_id: Some(agent.into()),
            from_state: None,
            to_state: None,
            reason: None,
            data: Some(serde_json::json!({
                "title": title,
                "description": description,
                "priority": priority,
                "ticket_type": ticket_type,
            })),
        })?;
        Ok(ticket)
    }

    pub fn delete_ticket(&self, id: i64, agent: &str) -> Result<(), TicketError> {
        self.storage.get_ticket(id)?; // verify exists
        // Prevent deleting tickets that have children
        let children = self.storage.get_children(id)?;
        if !children.is_empty() {
            return Err(TicketError::HasChildren(id));
        }
        let _ = agent; // recorded for audit but history is deleted with ticket
        self.storage.delete_ticket(id)?;
        Ok(())
    }

    pub fn get_ticket(&self, id: i64) -> Result<Ticket, TicketError> {
        self.storage.get_ticket(id)
    }

    pub fn list_tickets(&self, filter: TicketFilter) -> Result<Vec<Ticket>, TicketError> {
        self.storage.list_tickets(filter)
    }

    pub fn claim_ticket(&self, id: i64, agent: &str) -> Result<Ticket, TicketError> {
        let ticket = self.storage.get_ticket(id)?;

        if ticket.state != TicketState::Open && ticket.state != TicketState::Blocked {
            if let Some(ref owner) = ticket.claimed_by {
                return Err(TicketError::AlreadyClaimed(id, owner.clone()));
            }
            return Err(TicketError::InvalidTransition {
                from: ticket.state,
                to: TicketState::Claimed,
            });
        }

        if !can_transition(ticket.state, TicketState::Claimed) {
            return Err(TicketError::InvalidTransition {
                from: ticket.state,
                to: TicketState::Claimed,
            });
        }

        let from_state = ticket.state;
        let ticket = self
            .storage
            .update_ticket_state(id, TicketState::Claimed, Some(agent))?;
        self.storage.append_history(NewHistoryEvent {
            ticket_id: id,
            event_type: "claimed".into(),
            agent_id: Some(agent.into()),
            from_state: Some(from_state.as_str().into()),
            to_state: Some("claimed".into()),
            reason: None,
            data: None,
        })?;
        Ok(ticket)
    }

    pub fn release_ticket(&self, id: i64, agent: &str) -> Result<Ticket, TicketError> {
        let ticket = self.storage.get_ticket(id)?;

        if ticket.state != TicketState::Claimed {
            return Err(TicketError::InvalidTransition {
                from: ticket.state,
                to: TicketState::Open,
            });
        }

        let ticket = self
            .storage
            .update_ticket_state(id, TicketState::Open, None)?;
        self.storage.append_history(NewHistoryEvent {
            ticket_id: id,
            event_type: "released".into(),
            agent_id: Some(agent.into()),
            from_state: Some("claimed".into()),
            to_state: Some("open".into()),
            reason: None,
            data: None,
        })?;
        Ok(ticket)
    }

    pub fn transition_ticket(
        &self,
        id: i64,
        to: TicketState,
        agent: &str,
        reason: Option<&str>,
    ) -> Result<Ticket, TicketError> {
        let ticket = self.storage.get_ticket(id)?;

        if !can_transition(ticket.state, to) {
            return Err(TicketError::InvalidTransition {
                from: ticket.state,
                to,
            });
        }

        // Require reason when transitioning to Failed
        if to == TicketState::Failed && reason.is_none() {
            return Err(TicketError::ReasonRequired);
        }

        // Review → Done: blocked if requires_validation
        if ticket.state == TicketState::Review && to == TicketState::Done && ticket.requires_validation {
            return Err(TicketError::ValidationRequired(id));
        }

        // Review → Claimed (rejection): require reason
        if ticket.state == TicketState::Review && to == TicketState::Claimed && reason.is_none() {
            return Err(TicketError::RejectionReasonRequired);
        }

        // Check dependencies when moving to in_progress
        if to == TicketState::InProgress {
            let deps = self.storage.get_dependencies(id)?;
            for dep_id in &deps {
                let dep = self.storage.get_ticket(*dep_id)?;
                if dep.state != TicketState::Done {
                    return Err(TicketError::DependencyBlocked(id));
                }
            }
        }

        let from_state = ticket.state;
        let is_reopen = from_state.is_terminal() && to == TicketState::Open;
        let is_rejection = from_state == TicketState::Review && to == TicketState::Claimed;
        let is_verification = to == TicketState::Verified;

        let claimed_by = if to == TicketState::Open {
            None
        } else {
            ticket.claimed_by.as_deref().or(Some(agent))
        };
        let ticket = self.storage.update_ticket_state(id, to, claimed_by)?;

        // Set reopened flag when coming back from done/failed
        if is_reopen {
            self.storage.mark_reopened(id)?;
        }

        // Set verified_by when transitioning to Verified
        if is_verification {
            self.storage.set_verified_by(id, agent)?;
        }

        let event_type = if is_reopen {
            "reopened"
        } else if to == TicketState::Failed {
            "failed"
        } else if is_rejection {
            "rejected"
        } else if is_verification {
            "verified"
        } else {
            "transition"
        };

        let data = if to == TicketState::Failed {
            Some(serde_json::json!({
                "failed_by": agent,
                "reason": reason,
            }))
        } else if is_rejection {
            Some(serde_json::json!({
                "rejected_by": agent,
                "reason": reason,
            }))
        } else {
            None
        };

        self.storage.append_history(NewHistoryEvent {
            ticket_id: id,
            event_type: event_type.into(),
            agent_id: Some(agent.into()),
            from_state: Some(from_state.as_str().into()),
            to_state: Some(to.as_str().into()),
            reason: reason.map(|s| s.into()),
            data,
        })?;

        // Re-fetch to get updated fields (reopened flag, verified_by)
        if is_reopen || is_verification {
            return self.storage.get_ticket(id);
        }

        Ok(ticket)
    }

    pub fn add_dependency(
        &self,
        ticket_id: i64,
        depends_on_id: i64,
    ) -> Result<(), TicketError> {
        if ticket_id == depends_on_id {
            return Err(TicketError::SelfDependency(ticket_id));
        }
        // Verify both tickets exist
        self.storage.get_ticket(ticket_id)?;
        self.storage.get_ticket(depends_on_id)?;

        self.storage.add_dependency(ticket_id, depends_on_id)?;
        self.storage.append_history(NewHistoryEvent {
            ticket_id,
            event_type: "dependency_added".into(),
            agent_id: None,
            from_state: None,
            to_state: None,
            reason: None,
            data: Some(serde_json::json!({ "depends_on": depends_on_id })),
        })?;
        Ok(())
    }

    pub fn attach_artifact(
        &self,
        ticket_id: i64,
        kind: &str,
        content: &str,
        agent_id: &str,
    ) -> Result<i64, TicketError> {
        self.storage.get_ticket(ticket_id)?;
        let artifact_id =
            self.storage
                .add_artifact(ticket_id, kind, content, agent_id)?;
        self.storage.append_history(NewHistoryEvent {
            ticket_id,
            event_type: "artifact_attached".into(),
            agent_id: Some(agent_id.into()),
            from_state: None,
            to_state: None,
            reason: None,
            data: Some(serde_json::json!({ "artifact_id": artifact_id, "kind": kind })),
        })?;
        Ok(artifact_id)
    }

    pub fn update_context(
        &self,
        ticket_id: i64,
        new_context: TicketContext,
        agent: &str,
    ) -> Result<Ticket, TicketError> {
        let ticket = self.storage.get_ticket(ticket_id)?;

        let mut merged = ticket.context.unwrap_or_default();
        merged
            .merge(new_context)
            .map_err(|e| TicketError::ContextImmutable(e))?;

        self.storage.update_context(ticket_id, &merged)?;
        self.storage.append_history(NewHistoryEvent {
            ticket_id,
            event_type: "context_updated".into(),
            agent_id: Some(agent.into()),
            from_state: None,
            to_state: None,
            reason: None,
            data: None,
        })?;
        self.storage.get_ticket(ticket_id)
    }

    pub fn assign_ticket(
        &self,
        ticket_id: i64,
        assignee: Option<&str>,
        agent: &str,
    ) -> Result<Ticket, TicketError> {
        self.storage.get_ticket(ticket_id)?;
        self.storage.set_assignee(ticket_id, assignee)?;
        self.storage.append_history(NewHistoryEvent {
            ticket_id,
            event_type: "assigned".into(),
            agent_id: Some(agent.into()),
            from_state: None,
            to_state: None,
            reason: None,
            data: Some(serde_json::json!({ "assignee": assignee })),
        })?;
        self.storage.get_ticket(ticket_id)
    }

    pub fn add_tag(&self, ticket_id: i64, tag: &str, agent: &str) -> Result<Ticket, TicketError> {
        self.storage.get_ticket(ticket_id)?;
        self.storage.add_tag(ticket_id, tag)?;
        self.storage.append_history(NewHistoryEvent {
            ticket_id,
            event_type: "tag_added".into(),
            agent_id: Some(agent.into()),
            from_state: None,
            to_state: None,
            reason: None,
            data: Some(serde_json::json!({ "tag": tag })),
        })?;
        self.storage.get_ticket(ticket_id)
    }

    pub fn remove_tag(&self, ticket_id: i64, tag: &str, agent: &str) -> Result<Ticket, TicketError> {
        self.storage.get_ticket(ticket_id)?;
        self.storage.remove_tag(ticket_id, tag)?;
        self.storage.append_history(NewHistoryEvent {
            ticket_id,
            event_type: "tag_removed".into(),
            agent_id: Some(agent.into()),
            from_state: None,
            to_state: None,
            reason: None,
            data: Some(serde_json::json!({ "tag": tag })),
        })?;
        self.storage.get_ticket(ticket_id)
    }

    pub fn add_link(
        &self,
        source_id: i64,
        target_id: i64,
        link_type: &str,
        agent: &str,
    ) -> Result<Vec<TicketLink>, TicketError> {
        if source_id == target_id {
            return Err(TicketError::SelfDependency(source_id));
        }
        self.storage.get_ticket(source_id)?;
        self.storage.get_ticket(target_id)?;
        self.storage.add_link(source_id, target_id, link_type)?;
        self.storage.append_history(NewHistoryEvent {
            ticket_id: source_id,
            event_type: "link_added".into(),
            agent_id: Some(agent.into()),
            from_state: None,
            to_state: None,
            reason: None,
            data: Some(serde_json::json!({
                "target_id": target_id,
                "link_type": link_type,
            })),
        })?;
        self.storage.get_links(source_id)
    }

    pub fn remove_link(
        &self,
        source_id: i64,
        target_id: i64,
        link_type: &str,
        agent: &str,
    ) -> Result<Vec<TicketLink>, TicketError> {
        self.storage.remove_link(source_id, target_id, link_type)?;
        self.storage.append_history(NewHistoryEvent {
            ticket_id: source_id,
            event_type: "link_removed".into(),
            agent_id: Some(agent.into()),
            from_state: None,
            to_state: None,
            reason: None,
            data: Some(serde_json::json!({
                "target_id": target_id,
                "link_type": link_type,
            })),
        })?;
        self.storage.get_links(source_id)
    }

    pub fn get_links(&self, ticket_id: i64) -> Result<Vec<TicketLink>, TicketError> {
        self.storage.get_ticket(ticket_id)?;
        self.storage.get_links(ticket_id)
    }

    pub fn get_children(&self, parent_id: i64) -> Result<Vec<Ticket>, TicketError> {
        self.storage.get_ticket(parent_id)?;
        self.storage.get_children(parent_id)
    }

    pub fn get_subtree(&self, root_id: i64) -> Result<Vec<Ticket>, TicketError> {
        self.storage.get_ticket(root_id)?;
        self.storage.get_subtree(root_id)
    }

    pub fn add_comment(
        &self,
        ticket_id: i64,
        agent: &str,
        content: &str,
    ) -> Result<Comment, TicketError> {
        self.storage.get_ticket(ticket_id)?;
        let comment = self.storage.add_comment(ticket_id, agent, content)?;
        self.storage.append_history(NewHistoryEvent {
            ticket_id,
            event_type: "comment_added".into(),
            agent_id: Some(agent.into()),
            from_state: None,
            to_state: None,
            reason: None,
            data: Some(serde_json::json!({ "comment_id": comment.id })),
        })?;
        Ok(comment)
    }

    pub fn get_comments(&self, ticket_id: i64) -> Result<Vec<Comment>, TicketError> {
        self.storage.get_ticket(ticket_id)?;
        self.storage.get_comments(ticket_id)
    }

    pub fn mark_criterion(
        &self,
        ticket_id: i64,
        criterion_index: usize,
        met: bool,
        agent: &str,
    ) -> Result<Ticket, TicketError> {
        let ticket = self.storage.get_ticket(ticket_id)?;
        let mut ctx = ticket.context.unwrap_or_default();
        if criterion_index >= ctx.acceptance_criteria.len() {
            return Err(TicketError::ContextImmutable(format!(
                "criterion index {} out of range ({})",
                criterion_index,
                ctx.acceptance_criteria.len()
            )));
        }
        ctx.acceptance_criteria[criterion_index].met = Some(met);
        self.storage.update_context(ticket_id, &ctx)?;
        self.storage.append_history(NewHistoryEvent {
            ticket_id,
            event_type: "criterion_marked".into(),
            agent_id: Some(agent.into()),
            from_state: None,
            to_state: None,
            reason: None,
            data: Some(serde_json::json!({
                "criterion_index": criterion_index,
                "met": met,
            })),
        })?;
        self.storage.get_ticket(ticket_id)
    }

    pub fn get_dependencies(&self, ticket_id: i64) -> Result<Vec<i64>, TicketError> {
        self.storage.get_dependencies(ticket_id)
    }

    pub fn get_history(&self, ticket_id: i64) -> Result<Vec<HistoryEvent>, TicketError> {
        self.storage.get_ticket(ticket_id)?;
        self.storage.get_history(ticket_id)
    }

    // --- Projects ---

    pub fn create_project(&self, new_project: NewProject) -> Result<Project, TicketError> {
        self.storage.create_project(new_project)
    }

    pub fn get_project(&self, id: i64) -> Result<Project, TicketError> {
        self.storage.get_project(id)
    }

    pub fn get_project_by_name(&self, name: &str) -> Result<Project, TicketError> {
        self.storage.get_project_by_name(name)
    }

    pub fn list_projects(&self) -> Result<Vec<Project>, TicketError> {
        self.storage.list_projects()
    }

    pub fn set_ticket_project(
        &self,
        ticket_id: i64,
        project_id: Option<i64>,
        agent: &str,
    ) -> Result<Ticket, TicketError> {
        self.storage.get_ticket(ticket_id)?;
        if let Some(pid) = project_id {
            self.storage.get_project(pid)?;
        }
        self.storage.set_ticket_project(ticket_id, project_id)?;
        self.storage.append_history(NewHistoryEvent {
            ticket_id,
            event_type: "project_changed".into(),
            agent_id: Some(agent.into()),
            from_state: None,
            to_state: None,
            reason: None,
            data: Some(serde_json::json!({ "project_id": project_id })),
        })?;
        self.storage.get_ticket(ticket_id)
    }

    /// Calculate the depth of a ticket in the parent chain (0 = root ticket)
    fn get_depth(&self, ticket_id: i64) -> Result<usize, TicketError> {
        let mut depth = 0;
        let mut current = self.storage.get_ticket(ticket_id)?;
        while let Some(pid) = current.parent_id {
            depth += 1;
            current = self.storage.get_ticket(pid)?;
        }
        Ok(depth)
    }
}
