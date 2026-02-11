pub mod migrations;
pub mod sqlite;

use crate::core::comment::Comment;
use crate::core::error::TicketError;
use crate::core::history::{HistoryEvent, NewHistoryEvent};
use crate::core::project::{NewProject, Project};
use crate::core::ticket::{NewTicket, Ticket, TicketContext, TicketFilter, TicketLink, TicketState};

pub trait Storage {
    fn create_ticket(&self, new_ticket: NewTicket) -> Result<Ticket, TicketError>;
    fn get_ticket(&self, id: i64) -> Result<Ticket, TicketError>;
    fn list_tickets(&self, filter: TicketFilter) -> Result<Vec<Ticket>, TicketError>;
    fn update_ticket_state(
        &self,
        id: i64,
        state: TicketState,
        claimed_by: Option<&str>,
    ) -> Result<Ticket, TicketError>;

    fn update_ticket_fields(
        &self,
        id: i64,
        title: Option<&str>,
        description: Option<&str>,
        priority: Option<&str>,
        ticket_type: Option<&str>,
    ) -> Result<Ticket, TicketError>;

    fn delete_ticket(&self, id: i64) -> Result<(), TicketError>;

    fn mark_reopened(&self, id: i64) -> Result<(), TicketError>;

    fn set_assignee(&self, id: i64, assignee: Option<&str>) -> Result<(), TicketError>;

    fn set_verified_by(&self, id: i64, agent: &str) -> Result<(), TicketError>;

    fn update_context(&self, id: i64, context: &TicketContext) -> Result<(), TicketError>;

    fn add_tag(&self, ticket_id: i64, tag: &str) -> Result<(), TicketError>;
    fn remove_tag(&self, ticket_id: i64, tag: &str) -> Result<(), TicketError>;
    fn get_tags(&self, ticket_id: i64) -> Result<Vec<String>, TicketError>;

    fn get_children(&self, parent_id: i64) -> Result<Vec<Ticket>, TicketError>;
    fn get_subtree(&self, root_id: i64) -> Result<Vec<Ticket>, TicketError>;

    fn add_dependency(&self, ticket_id: i64, depends_on_id: i64) -> Result<(), TicketError>;
    fn get_dependencies(&self, ticket_id: i64) -> Result<Vec<i64>, TicketError>;

    fn add_link(&self, source_id: i64, target_id: i64, link_type: &str) -> Result<(), TicketError>;
    fn remove_link(&self, source_id: i64, target_id: i64, link_type: &str) -> Result<(), TicketError>;
    fn get_links(&self, ticket_id: i64) -> Result<Vec<TicketLink>, TicketError>;

    fn append_history(&self, event: NewHistoryEvent) -> Result<HistoryEvent, TicketError>;
    fn get_history(&self, ticket_id: i64) -> Result<Vec<HistoryEvent>, TicketError>;

    fn add_artifact(
        &self,
        ticket_id: i64,
        kind: &str,
        content: &str,
        agent_id: &str,
    ) -> Result<i64, TicketError>;

    fn add_comment(
        &self,
        ticket_id: i64,
        agent_id: &str,
        content: &str,
    ) -> Result<Comment, TicketError>;
    fn get_comments(&self, ticket_id: i64) -> Result<Vec<Comment>, TicketError>;

    // Projects
    fn create_project(&self, new_project: NewProject) -> Result<Project, TicketError>;
    fn get_project(&self, id: i64) -> Result<Project, TicketError>;
    fn get_project_by_name(&self, name: &str) -> Result<Project, TicketError>;
    fn list_projects(&self) -> Result<Vec<Project>, TicketError>;
    fn set_ticket_project(&self, ticket_id: i64, project_id: Option<i64>) -> Result<(), TicketError>;
}
