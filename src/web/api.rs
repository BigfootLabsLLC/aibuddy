use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::Json;
use serde::Deserialize;
use serde_json::json;

use crate::core::ticket::{TicketFilter, TicketState};

use super::AppState;

type ApiResult<T> = Result<Json<T>, (StatusCode, Json<serde_json::Value>)>;

fn service_err(e: impl std::fmt::Display) -> (StatusCode, Json<serde_json::Value>) {
    let msg = e.to_string();
    let status = if msg.contains("not found") {
        StatusCode::NOT_FOUND
    } else if msg.contains("invalid") || msg.contains("required") || msg.contains("blocked") {
        StatusCode::BAD_REQUEST
    } else {
        StatusCode::INTERNAL_SERVER_ERROR
    };
    (status, Json(json!({ "error": msg })))
}

#[derive(Deserialize)]
pub struct ListParams {
    pub state: Option<String>,
    pub priority: Option<String>,
    pub claimed_by: Option<String>,
    pub creator: Option<String>,
    pub assignee: Option<String>,
    pub tag: Option<String>,
    pub ticket_type: Option<String>,
    pub project_id: Option<i64>,
}

pub async fn list_tickets(
    State(state): State<AppState>,
    Query(params): Query<ListParams>,
) -> ApiResult<serde_json::Value> {
    let service = state.service.lock().unwrap();
    let filter = TicketFilter {
        state: params
            .state
            .as_deref()
            .map(|s| s.parse().map_err(|e: String| e))
            .transpose()
            .map_err(service_err)?,
        priority: params
            .priority
            .as_deref()
            .map(|s| s.parse().map_err(|e: String| e))
            .transpose()
            .map_err(service_err)?,
        claimed_by: params.claimed_by,
        creator: params.creator,
        assignee: params.assignee,
        tag: params.tag,
        project_id: params.project_id,
    };
    let tickets = service.list_tickets(filter).map_err(service_err)?;

    // Build response with dependencies for each ticket
    let result: Vec<serde_json::Value> = tickets
        .iter()
        .map(|t| {
            let deps = service.get_dependencies(t.id).unwrap_or_default();
            let mut v = serde_json::to_value(t).unwrap();
            if !deps.is_empty() {
                v["depends_on"] = json!(deps);
            }
            // Filter by ticket_type if requested (not in TicketFilter)
            v
        })
        .filter(|v| {
            if let Some(ref tt) = params.ticket_type {
                v["ticket_type"].as_str() == Some(tt.as_str())
            } else {
                true
            }
        })
        .collect();

    Ok(Json(json!(result)))
}

pub async fn get_ticket(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> ApiResult<serde_json::Value> {
    let service = state.service.lock().unwrap();
    let ticket = service.get_ticket(id).map_err(service_err)?;
    let deps = service.get_dependencies(id).unwrap_or_default();
    let children = service.get_children(id).unwrap_or_default();
    let comments = service.get_comments(id).unwrap_or_default();
    let history = service.get_history(id).unwrap_or_default();
    let links = service.get_links(id).unwrap_or_default();

    let mut v = serde_json::to_value(&ticket).unwrap();
    if !deps.is_empty() {
        v["depends_on"] = json!(deps);
    }
    if !children.is_empty() {
        let child_summaries: Vec<_> = children
            .iter()
            .map(|c| {
                json!({
                    "id": c.id,
                    "title": c.title,
                    "state": c.state,
                    "priority": c.priority,
                })
            })
            .collect();
        v["children"] = json!(child_summaries);
    }
    v["comments"] = json!(comments);
    v["history"] = json!(history);
    if !links.is_empty() {
        v["links"] = json!(links);
    }

    Ok(Json(v))
}

#[derive(Deserialize)]
pub struct TransitionBody {
    pub to: String,
    pub agent: Option<String>,
    pub reason: Option<String>,
}

pub async fn transition_ticket(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<TransitionBody>,
) -> ApiResult<serde_json::Value> {
    let to_state: TicketState = body.to.parse().map_err(service_err)?;
    let agent = body.agent.as_deref().unwrap_or("human");

    let ticket = {
        let service = state.service.lock().unwrap();

        // If transitioning to claimed, use claim_ticket for proper semantics
        if to_state == TicketState::Claimed {
            service.claim_ticket(id, agent).map_err(service_err)?
        } else {
            service
                .transition_ticket(id, to_state, agent, body.reason.as_deref())
                .map_err(service_err)?
        }
    };

    // Broadcast SSE event
    let _ = state.events_tx.send(super::sse::SseEvent {
        event_type: "ticket_updated".into(),
        data: json!({
            "id": ticket.id,
            "state": ticket.state,
            "title": ticket.title,
        }),
    });

    Ok(Json(serde_json::to_value(&ticket).unwrap()))
}

#[derive(Deserialize)]
pub struct CommentBody {
    pub content: String,
    pub agent: Option<String>,
}

pub async fn add_comment(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<CommentBody>,
) -> ApiResult<serde_json::Value> {
    let agent = body.agent.as_deref().unwrap_or("human");
    let comment = {
        let service = state.service.lock().unwrap();
        service
            .add_comment(id, agent, &body.content)
            .map_err(service_err)?
    };

    // Broadcast SSE event
    let _ = state.events_tx.send(super::sse::SseEvent {
        event_type: "comment_added".into(),
        data: json!({
            "ticket_id": id,
            "comment_id": comment.id,
        }),
    });

    Ok(Json(serde_json::to_value(&comment).unwrap()))
}

pub async fn get_comments(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> ApiResult<serde_json::Value> {
    let service = state.service.lock().unwrap();
    let comments = service.get_comments(id).map_err(service_err)?;
    Ok(Json(json!(comments)))
}

pub async fn get_history(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> ApiResult<serde_json::Value> {
    let service = state.service.lock().unwrap();
    let history = service.get_history(id).map_err(service_err)?;
    Ok(Json(json!(history)))
}

pub async fn get_dependencies(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> ApiResult<serde_json::Value> {
    let service = state.service.lock().unwrap();
    let deps = service.get_dependencies(id).map_err(service_err)?;
    Ok(Json(json!(deps)))
}

#[derive(Deserialize)]
pub struct MarkCriterionBody {
    pub met: bool,
    pub agent: Option<String>,
}

pub async fn mark_criterion(
    State(state): State<AppState>,
    Path((id, index)): Path<(i64, usize)>,
    Json(body): Json<MarkCriterionBody>,
) -> ApiResult<serde_json::Value> {
    let agent = body.agent.as_deref().unwrap_or("human");
    let ticket = {
        let service = state.service.lock().unwrap();
        service
            .mark_criterion(id, index, body.met, agent)
            .map_err(service_err)?
    };

    let _ = state.events_tx.send(super::sse::SseEvent {
        event_type: "ticket_updated".into(),
        data: json!({
            "id": ticket.id,
            "state": ticket.state,
            "title": ticket.title,
        }),
    });

    Ok(Json(serde_json::to_value(&ticket).unwrap()))
}

pub async fn get_children(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> ApiResult<serde_json::Value> {
    let service = state.service.lock().unwrap();
    let children = service.get_children(id).map_err(service_err)?;
    Ok(Json(json!(children)))
}

#[derive(Deserialize)]
pub struct CreateBody {
    pub title: String,
    pub description: Option<String>,
    pub ticket_type: Option<String>,
    pub priority: Option<String>,
    pub parent_id: Option<i64>,
    pub project_id: Option<i64>,
}

pub async fn create_ticket(
    State(state): State<AppState>,
    Json(body): Json<CreateBody>,
) -> ApiResult<serde_json::Value> {
    let priority = body
        .priority
        .as_deref()
        .map(|s| s.parse().map_err(|e: String| e))
        .transpose()
        .map_err(service_err)?;

    let ticket = {
        let service = state.service.lock().unwrap();
        service
            .create_ticket(crate::core::ticket::NewTicket {
                title: body.title,
                description: body.description,
                ticket_type: body.ticket_type,
                priority,
                creator: "human".into(),
                assignee: None,
                parent_id: body.parent_id,
                project_id: body.project_id,
                requires_validation: false,
                context: None,
            })
            .map_err(service_err)?
    };

    let _ = state.events_tx.send(super::sse::SseEvent {
        event_type: "ticket_updated".into(),
        data: json!({
            "id": ticket.id,
            "state": ticket.state,
            "title": ticket.title,
        }),
    });

    Ok(Json(serde_json::to_value(&ticket).unwrap()))
}

pub async fn list_projects(
    State(state): State<AppState>,
) -> ApiResult<serde_json::Value> {
    let service = state.service.lock().unwrap();
    let projects = service.list_projects().map_err(service_err)?;
    Ok(Json(json!(projects)))
}
