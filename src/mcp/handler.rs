use std::sync::{Arc, Mutex};

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::{ServerHandler, tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::core::service::TicketService;
use crate::storage::sqlite::SqliteStorage;

#[derive(Clone)]
pub struct TicketMcpServer {
    service: Arc<Mutex<TicketService<SqliteStorage>>>,
    tool_router: ToolRouter<Self>,
}

impl TicketMcpServer {
    pub fn new(service: TicketService<SqliteStorage>) -> Self {
        Self {
            service: Arc::new(Mutex::new(service)),
            tool_router: Self::tool_router(),
        }
    }
}

// Parameter types for MCP tools
#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateParams {
    pub title: String,
    pub description: Option<String>,
    pub ticket_type: Option<String>,
    pub priority: Option<String>,
    pub creator: String,
    pub assignee: Option<String>,
    pub parent_id: Option<i64>,
    pub project_id: Option<i64>,
    /// Require human validation before marking done (must go through verified state)
    #[serde(default)]
    pub requires_validation: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AssignParams {
    pub id: i64,
    /// Agent to assign to (null to unassign)
    pub assignee: Option<String>,
    pub agent: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpdateParams {
    pub id: i64,
    pub title: Option<String>,
    pub description: Option<String>,
    pub priority: Option<String>,
    pub ticket_type: Option<String>,
    pub agent: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DeleteParams {
    pub id: i64,
    pub agent: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GetParams {
    pub id: i64,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListParams {
    pub state: Option<String>,
    pub priority: Option<String>,
    pub claimed_by: Option<String>,
    pub assignee: Option<String>,
    pub creator: Option<String>,
    pub tag: Option<String>,
    pub project_id: Option<i64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct TagParams {
    pub id: i64,
    pub tag: String,
    pub agent: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ClaimParams {
    pub id: i64,
    pub agent: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ReleaseParams {
    pub id: i64,
    pub agent: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct TransitionParams {
    pub id: i64,
    pub to: String,
    pub agent: String,
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AttachParams {
    pub id: i64,
    pub kind: String,
    pub content: String,
    pub agent: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct LinkParams {
    pub source_id: i64,
    pub target_id: i64,
    /// Link type: blocks, relates_to, duplicates
    pub link_type: String,
    pub agent: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DependParams {
    pub id: i64,
    pub depends_on: i64,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ChildrenParams {
    pub id: i64,
    /// If true, return full subtree recursively
    #[serde(default)]
    pub recursive: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct UpdateContextParams {
    pub id: i64,
    pub context: serde_json::Value,
    pub agent: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CommentParams {
    pub id: i64,
    pub content: String,
    pub agent: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct MarkCriterionParams {
    pub id: i64,
    /// Zero-based index of the acceptance criterion
    pub index: usize,
    /// Whether the criterion is met
    pub met: bool,
    pub agent: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct HistoryParams {
    pub id: i64,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateProjectParams {
    pub name: String,
    pub description: Option<String>,
    pub parent_id: Option<i64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SetProjectParams {
    pub ticket_id: i64,
    /// Project ID (null to clear)
    pub project_id: Option<i64>,
    pub agent: String,
}

#[tool_router]
impl TicketMcpServer {
    #[tool(description = "Create a new ticket")]
    async fn create_ticket(&self, Parameters(params): Parameters<CreateParams>) -> String {
        let svc = self.service.lock().unwrap();
        let priority = params.priority.and_then(|p| p.parse().ok());
        match svc.create_ticket(crate::core::ticket::NewTicket {
            title: params.title,
            description: params.description,
            ticket_type: params.ticket_type,
            priority,
            creator: params.creator,
            assignee: params.assignee,
            parent_id: params.parent_id,
            project_id: params.project_id,
            requires_validation: params.requires_validation,
            context: None,
        }) {
            Ok(ticket) => serde_json::to_string_pretty(&ticket).unwrap(),
            Err(e) => format_error(e),
        }
    }

    #[tool(description = "Update a ticket's fields (title, description, priority, ticket_type)")]
    async fn update_ticket(&self, Parameters(params): Parameters<UpdateParams>) -> String {
        let svc = self.service.lock().unwrap();
        match svc.update_ticket(
            params.id,
            params.title.as_deref(),
            params.description.as_deref(),
            params.priority.as_deref(),
            params.ticket_type.as_deref(),
            &params.agent,
        ) {
            Ok(ticket) => serde_json::to_string_pretty(&ticket).unwrap(),
            Err(e) => format_error(e),
        }
    }

    #[tool(description = "Delete a ticket by ID")]
    async fn delete_ticket(&self, Parameters(params): Parameters<DeleteParams>) -> String {
        let svc = self.service.lock().unwrap();
        match svc.delete_ticket(params.id, &params.agent) {
            Ok(()) => serde_json::to_string_pretty(&serde_json::json!({ "deleted": params.id })).unwrap(),
            Err(e) => format_error(e),
        }
    }

    #[tool(description = "Get a ticket by ID")]
    async fn get_ticket(&self, Parameters(params): Parameters<GetParams>) -> String {
        let svc = self.service.lock().unwrap();
        match svc.get_ticket(params.id) {
            Ok(ticket) => serde_json::to_string_pretty(&ticket).unwrap(),
            Err(e) => format_error(e),
        }
    }

    #[tool(description = "List tickets with optional filters")]
    async fn list_tickets(&self, Parameters(params): Parameters<ListParams>) -> String {
        let svc = self.service.lock().unwrap();
        let filter = crate::core::ticket::TicketFilter {
            state: params.state.and_then(|s| s.parse().ok()),
            priority: params.priority.and_then(|p| p.parse().ok()),
            claimed_by: params.claimed_by,
            assignee: params.assignee,
            creator: params.creator,
            tag: params.tag,
            project_id: params.project_id,
        };
        match svc.list_tickets(filter) {
            Ok(tickets) => serde_json::to_string_pretty(&tickets).unwrap(),
            Err(e) => format_error(e),
        }
    }

    #[tool(description = "Claim a ticket for an agent")]
    async fn claim_ticket(&self, Parameters(params): Parameters<ClaimParams>) -> String {
        let svc = self.service.lock().unwrap();
        match svc.claim_ticket(params.id, &params.agent) {
            Ok(ticket) => serde_json::to_string_pretty(&ticket).unwrap(),
            Err(e) => format_error(e),
        }
    }

    #[tool(description = "Release a claimed ticket back to open")]
    async fn release_ticket(&self, Parameters(params): Parameters<ReleaseParams>) -> String {
        let svc = self.service.lock().unwrap();
        match svc.release_ticket(params.id, &params.agent) {
            Ok(ticket) => serde_json::to_string_pretty(&ticket).unwrap(),
            Err(e) => format_error(e),
        }
    }

    #[tool(description = "Transition a ticket to a new state")]
    async fn transition_ticket(
        &self,
        Parameters(params): Parameters<TransitionParams>,
    ) -> String {
        let svc = self.service.lock().unwrap();
        let to_state = match params.to.parse() {
            Ok(s) => s,
            Err(e) => return format!(r#"{{"error": "{}"}}"#, e),
        };
        match svc.transition_ticket(params.id, to_state, &params.agent, params.reason.as_deref()) {
            Ok(ticket) => serde_json::to_string_pretty(&ticket).unwrap(),
            Err(e) => format_error(e),
        }
    }

    #[tool(description = "Attach an artifact to a ticket")]
    async fn attach_artifact(&self, Parameters(params): Parameters<AttachParams>) -> String {
        let svc = self.service.lock().unwrap();
        match svc.attach_artifact(params.id, &params.kind, &params.content, &params.agent) {
            Ok(id) => serde_json::to_string_pretty(&serde_json::json!({
                "artifact_id": id,
                "ticket_id": params.id,
            }))
            .unwrap(),
            Err(e) => format_error(e),
        }
    }

    #[tool(description = "Add a typed link between tickets (blocks, relates_to, duplicates)")]
    async fn add_link(&self, Parameters(params): Parameters<LinkParams>) -> String {
        let svc = self.service.lock().unwrap();
        match svc.add_link(params.source_id, params.target_id, &params.link_type, &params.agent) {
            Ok(links) => serde_json::to_string_pretty(&links).unwrap(),
            Err(e) => format_error(e),
        }
    }

    #[tool(description = "Remove a link between tickets")]
    async fn remove_link(&self, Parameters(params): Parameters<LinkParams>) -> String {
        let svc = self.service.lock().unwrap();
        match svc.remove_link(params.source_id, params.target_id, &params.link_type, &params.agent) {
            Ok(links) => serde_json::to_string_pretty(&links).unwrap(),
            Err(e) => format_error(e),
        }
    }

    #[tool(description = "Get all links for a ticket")]
    async fn get_links(&self, Parameters(params): Parameters<GetParams>) -> String {
        let svc = self.service.lock().unwrap();
        match svc.get_links(params.id) {
            Ok(links) => serde_json::to_string_pretty(&links).unwrap(),
            Err(e) => format_error(e),
        }
    }

    #[tool(description = "Add a dependency between tickets")]
    async fn add_dependency(&self, Parameters(params): Parameters<DependParams>) -> String {
        let svc = self.service.lock().unwrap();
        match svc.add_dependency(params.id, params.depends_on) {
            Ok(()) => serde_json::to_string_pretty(&serde_json::json!({
                "ticket_id": params.id,
                "depends_on": params.depends_on,
            }))
            .unwrap(),
            Err(e) => format_error(e),
        }
    }

    #[tool(description = "Assign a ticket to an agent (separate from claiming)")]
    async fn assign_ticket(&self, Parameters(params): Parameters<AssignParams>) -> String {
        let svc = self.service.lock().unwrap();
        match svc.assign_ticket(params.id, params.assignee.as_deref(), &params.agent) {
            Ok(ticket) => serde_json::to_string_pretty(&ticket).unwrap(),
            Err(e) => format_error(e),
        }
    }

    #[tool(description = "Add a tag to a ticket")]
    async fn add_tag(&self, Parameters(params): Parameters<TagParams>) -> String {
        let svc = self.service.lock().unwrap();
        match svc.add_tag(params.id, &params.tag, &params.agent) {
            Ok(ticket) => serde_json::to_string_pretty(&ticket).unwrap(),
            Err(e) => format_error(e),
        }
    }

    #[tool(description = "Remove a tag from a ticket")]
    async fn remove_tag(&self, Parameters(params): Parameters<TagParams>) -> String {
        let svc = self.service.lock().unwrap();
        match svc.remove_tag(params.id, &params.tag, &params.agent) {
            Ok(ticket) => serde_json::to_string_pretty(&ticket).unwrap(),
            Err(e) => format_error(e),
        }
    }

    #[tool(description = "Get child tickets (direct children or full subtree)")]
    async fn get_children(&self, Parameters(params): Parameters<ChildrenParams>) -> String {
        let svc = self.service.lock().unwrap();
        let result = if params.recursive {
            svc.get_subtree(params.id)
        } else {
            svc.get_children(params.id)
        };
        match result {
            Ok(tickets) => serde_json::to_string_pretty(&tickets).unwrap(),
            Err(e) => format_error(e),
        }
    }

    #[tool(description = "Update ticket context (append-only structured data: code_refs, environment, acceptance_criteria, prior_attempts, input_artifacts, custom)")]
    async fn update_context(
        &self,
        Parameters(params): Parameters<UpdateContextParams>,
    ) -> String {
        let svc = self.service.lock().unwrap();
        let ctx: crate::core::ticket::TicketContext = match serde_json::from_value(params.context) {
            Ok(c) => c,
            Err(e) => return format!(r#"{{"error": "invalid_context", "message": "{}"}}"#, e),
        };
        match svc.update_context(params.id, ctx, &params.agent) {
            Ok(ticket) => serde_json::to_string_pretty(&ticket).unwrap(),
            Err(e) => format_error(e),
        }
    }

    #[tool(description = "Add a comment to a ticket")]
    async fn add_comment(&self, Parameters(params): Parameters<CommentParams>) -> String {
        let svc = self.service.lock().unwrap();
        match svc.add_comment(params.id, &params.agent, &params.content) {
            Ok(comment) => serde_json::to_string_pretty(&comment).unwrap(),
            Err(e) => format_error(e),
        }
    }

    #[tool(description = "List comments on a ticket")]
    async fn get_comments(&self, Parameters(params): Parameters<GetParams>) -> String {
        let svc = self.service.lock().unwrap();
        match svc.get_comments(params.id) {
            Ok(comments) => serde_json::to_string_pretty(&comments).unwrap(),
            Err(e) => format_error(e),
        }
    }

    #[tool(description = "Mark an acceptance criterion as passed or failed")]
    async fn mark_criterion(
        &self,
        Parameters(params): Parameters<MarkCriterionParams>,
    ) -> String {
        let svc = self.service.lock().unwrap();
        match svc.mark_criterion(params.id, params.index, params.met, &params.agent) {
            Ok(ticket) => serde_json::to_string_pretty(&ticket).unwrap(),
            Err(e) => format_error(e),
        }
    }

    #[tool(description = "Get history events for a ticket")]
    async fn get_history(&self, Parameters(params): Parameters<HistoryParams>) -> String {
        let svc = self.service.lock().unwrap();
        match svc.get_history(params.id) {
            Ok(events) => serde_json::to_string_pretty(&events).unwrap(),
            Err(e) => format_error(e),
        }
    }

    #[tool(description = "Create a new project")]
    async fn create_project(
        &self,
        Parameters(params): Parameters<CreateProjectParams>,
    ) -> String {
        let svc = self.service.lock().unwrap();
        match svc.create_project(crate::core::project::NewProject {
            name: params.name,
            description: params.description,
            parent_id: params.parent_id,
        }) {
            Ok(project) => serde_json::to_string_pretty(&project).unwrap(),
            Err(e) => format_error(e),
        }
    }

    #[tool(description = "List all projects")]
    async fn list_projects(&self) -> String {
        let svc = self.service.lock().unwrap();
        match svc.list_projects() {
            Ok(projects) => serde_json::to_string_pretty(&projects).unwrap(),
            Err(e) => format_error(e),
        }
    }

    #[tool(description = "Set or clear the project for a ticket")]
    async fn set_ticket_project(
        &self,
        Parameters(params): Parameters<SetProjectParams>,
    ) -> String {
        let svc = self.service.lock().unwrap();
        match svc.set_ticket_project(params.ticket_id, params.project_id, &params.agent) {
            Ok(ticket) => serde_json::to_string_pretty(&ticket).unwrap(),
            Err(e) => format_error(e),
        }
    }
}

fn format_error(e: crate::core::error::TicketError) -> String {
    serde_json::to_string_pretty(&serde_json::json!({
        "error": e.error_code(),
        "message": e.to_string(),
    }))
    .unwrap()
}

#[tool_handler]
impl ServerHandler for TicketMcpServer {
    fn get_info(&self) -> rmcp::model::ServerInfo {
        rmcp::model::ServerInfo {
            capabilities: rmcp::model::ServerCapabilities::builder()
                .enable_tools()
                .enable_tool_list_changed()
                .build(),
            instructions: Some("AI agent ticket tracking system".into()),
            ..Default::default()
        }
    }
}
