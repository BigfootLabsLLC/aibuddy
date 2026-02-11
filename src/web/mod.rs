mod api;
mod pages;
mod sse;

use std::sync::{Arc, Mutex};

use anyhow::Result;
use axum::Router;
use tokio::net::TcpListener;
use tokio::sync::broadcast;

use crate::core::service::TicketService;
use crate::storage::sqlite::SqliteStorage;

pub type SharedService = Arc<Mutex<TicketService<SqliteStorage>>>;

/// SSE event broadcast channel
pub type EventTx = broadcast::Sender<sse::SseEvent>;

#[derive(Clone)]
pub struct AppState {
    pub service: SharedService,
    pub events_tx: EventTx,
}

pub async fn serve_web(db_path: &str, port: u16) -> Result<()> {
    let storage = SqliteStorage::open(db_path)?;
    let service = TicketService::new(storage);
    let shared: SharedService = Arc::new(Mutex::new(service));
    let (events_tx, _) = broadcast::channel::<sse::SseEvent>(256);

    let state = AppState {
        service: shared,
        events_tx,
    };

    let app = Router::new()
        .route("/", axum::routing::get(pages::index_page))
        .route("/tickets/{id}", axum::routing::get(pages::ticket_page))
        .route("/api/health", axum::routing::get(health))
        .route("/api/tickets", axum::routing::get(api::list_tickets).post(api::create_ticket))
        .route("/api/tickets/{id}", axum::routing::get(api::get_ticket))
        .route(
            "/api/tickets/{id}/transition",
            axum::routing::post(api::transition_ticket),
        )
        .route(
            "/api/tickets/{id}/comments",
            axum::routing::get(api::get_comments).post(api::add_comment),
        )
        .route(
            "/api/tickets/{id}/criteria/{index}",
            axum::routing::post(api::mark_criterion),
        )
        .route(
            "/api/tickets/{id}/history",
            axum::routing::get(api::get_history),
        )
        .route(
            "/api/tickets/{id}/dependencies",
            axum::routing::get(api::get_dependencies),
        )
        .route(
            "/api/tickets/{id}/children",
            axum::routing::get(api::get_children),
        )
        .route("/api/projects", axum::routing::get(api::list_projects))
        .route("/api/events", axum::routing::get(sse::sse_handler))
        .with_state(state);

    let addr = format!("0.0.0.0:{port}");
    eprintln!("aibuddy web server listening on http://localhost:{port}");
    let listener = TcpListener::bind(&addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

async fn health() -> &'static str {
    "ok"
}
