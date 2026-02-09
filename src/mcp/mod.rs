pub mod handler;

use anyhow::Result;
use rmcp::transport::io::stdio;
use rmcp::ServiceExt;

use crate::core::service::TicketService;
use crate::storage::sqlite::SqliteStorage;
use handler::TicketMcpServer;

pub async fn serve_mcp(db_path: &str) -> Result<()> {
    let storage = SqliteStorage::open(db_path)?;
    let service = TicketService::new(storage);
    let server = TicketMcpServer::new(service);

    let transport = stdio();
    let ct = server.serve(transport).await?;
    ct.waiting().await?;
    Ok(())
}
