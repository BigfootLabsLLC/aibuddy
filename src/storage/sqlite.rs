use chrono::Utc;
use rusqlite::{params, Connection};

use super::migrations::{SCHEMA_V1, SCHEMA_V2, ADD_PROJECT_ID_COLUMN, INSERT_DEFAULT_PROJECT, ADD_REQUIRES_VALIDATION_COLUMN, ADD_VERIFIED_BY_COLUMN};
use super::Storage;
use crate::core::comment::Comment;
use crate::core::error::TicketError;
use crate::core::history::{HistoryEvent, NewHistoryEvent};
use crate::core::project::{NewProject, Project};
use crate::core::ticket::{NewTicket, Priority, Ticket, TicketFilter, TicketLink, TicketState};

pub struct SqliteStorage {
    conn: Connection,
}

impl SqliteStorage {
    pub fn open(path: &str) -> Result<Self, TicketError> {
        let conn = Connection::open(path)?;
        let storage = Self { conn };
        storage.setup()?;
        Ok(storage)
    }

    pub fn open_in_memory() -> Result<Self, TicketError> {
        let conn = Connection::open_in_memory()?;
        let storage = Self { conn };
        storage.setup()?;
        Ok(storage)
    }

    fn load_tags(&self, ticket: &mut Ticket) -> Result<(), TicketError> {
        let mut stmt = self
            .conn
            .prepare("SELECT tag FROM ticket_tags WHERE ticket_id = ?1 ORDER BY tag")?;
        let tags = stmt
            .query_map(params![ticket.id], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        ticket.tags = tags;
        Ok(())
    }

    fn load_tags_for_tickets(&self, tickets: &mut [Ticket]) -> Result<(), TicketError> {
        for ticket in tickets.iter_mut() {
            self.load_tags(ticket)?;
        }
        Ok(())
    }

    fn setup(&self) -> Result<(), TicketError> {
        self.conn.execute_batch(
            "PRAGMA journal_mode=WAL;
             PRAGMA foreign_keys=ON;
             PRAGMA busy_timeout=5000;",
        )?;
        self.conn.execute_batch(SCHEMA_V1)?;

        // V2: projects table + project_id on tickets
        self.conn.execute_batch(SCHEMA_V2)?;
        // Add project_id column if it doesn't exist (idempotent)
        let has_project_id: bool = self
            .conn
            .prepare("SELECT project_id FROM tickets LIMIT 0")
            .is_ok();
        if !has_project_id {
            self.conn.execute_batch(ADD_PROJECT_ID_COLUMN)?;
        }
        self.conn.execute_batch(INSERT_DEFAULT_PROJECT)?;

        // V3: requires_validation and verified_by columns
        let has_requires_validation: bool = self
            .conn
            .prepare("SELECT requires_validation FROM tickets LIMIT 0")
            .is_ok();
        if !has_requires_validation {
            self.conn.execute_batch(ADD_REQUIRES_VALIDATION_COLUMN)?;
            self.conn.execute_batch(ADD_VERIFIED_BY_COLUMN)?;
        }
        Ok(())
    }

    fn row_to_ticket(row: &rusqlite::Row) -> rusqlite::Result<Ticket> {
        let state_str: String = row.get("state")?;
        let priority_str: String = row.get("priority")?;
        let context_str: Option<String> = row.get("context")?;
        let created_at_str: String = row.get("created_at")?;
        let updated_at_str: String = row.get("updated_at")?;
        let reopened: i32 = row.get("reopened")?;
        let requires_validation: i32 = row.get("requires_validation")?;

        Ok(Ticket {
            id: row.get("id")?,
            ticket_type: row.get("ticket_type")?,
            priority: priority_str
                .parse::<Priority>()
                .unwrap_or(Priority::Medium),
            state: state_str
                .parse::<TicketState>()
                .unwrap_or(TicketState::Open),
            title: row.get("title")?,
            description: row.get("description")?,
            creator: row.get("creator")?,
            claimed_by: row.get("claimed_by")?,
            assignee: row.get("assignee")?,
            reopened: reopened != 0,
            requires_validation: requires_validation != 0,
            verified_by: row.get("verified_by")?,
            parent_id: row.get("parent_id")?,
            project_id: row.get("project_id")?,
            tags: Vec::new(), // populated after query
            context: context_str.and_then(|s| serde_json::from_str(&s).ok()),
            created_at: chrono::DateTime::parse_from_rfc3339(&created_at_str)
                .map(|dt| dt.with_timezone(&Utc))
                .unwrap_or_else(|_| Utc::now()),
            updated_at: chrono::DateTime::parse_from_rfc3339(&updated_at_str)
                .map(|dt| dt.with_timezone(&Utc))
                .unwrap_or_else(|_| Utc::now()),
        })
    }
}

impl Storage for SqliteStorage {
    fn create_ticket(&self, new_ticket: NewTicket) -> Result<Ticket, TicketError> {
        let now = Utc::now().to_rfc3339();
        let priority = new_ticket.priority.unwrap_or(Priority::Medium);
        let ticket_type = new_ticket.ticket_type.unwrap_or_else(|| "task".into());
        let description = new_ticket.description.unwrap_or_default();
        let context = new_ticket
            .context
            .as_ref()
            .map(|c| serde_json::to_string(c).unwrap());

        self.conn.execute(
            "INSERT INTO tickets (ticket_type, priority, state, title, description, creator, assignee, parent_id, project_id, requires_validation, context, created_at, updated_at)
             VALUES (?1, ?2, 'open', ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                ticket_type,
                priority.to_string(),
                new_ticket.title,
                description,
                new_ticket.creator,
                new_ticket.assignee,
                new_ticket.parent_id,
                new_ticket.project_id,
                new_ticket.requires_validation as i32,
                context,
                now,
                now,
            ],
        )?;

        let id = self.conn.last_insert_rowid();
        self.get_ticket(id)
    }

    fn get_ticket(&self, id: i64) -> Result<Ticket, TicketError> {
        let mut ticket = self
            .conn
            .query_row("SELECT * FROM tickets WHERE id = ?1", params![id], |row| {
                Self::row_to_ticket(row)
            })
            .map_err(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => TicketError::NotFound(id),
                other => TicketError::Storage(other),
            })?;
        self.load_tags(&mut ticket)?;
        Ok(ticket)
    }

    fn list_tickets(&self, filter: TicketFilter) -> Result<Vec<Ticket>, TicketError> {
        let mut sql = "SELECT * FROM tickets WHERE 1=1".to_string();
        let mut param_values: Vec<Box<dyn rusqlite::types::ToSql>> = Vec::new();

        if let Some(ref state) = filter.state {
            param_values.push(Box::new(state.as_str().to_string()));
            sql.push_str(&format!(" AND state = ?{}", param_values.len()));
        }
        if let Some(ref priority) = filter.priority {
            param_values.push(Box::new(priority.to_string()));
            sql.push_str(&format!(" AND priority = ?{}", param_values.len()));
        }
        if let Some(ref claimed_by) = filter.claimed_by {
            param_values.push(Box::new(claimed_by.clone()));
            sql.push_str(&format!(" AND claimed_by = ?{}", param_values.len()));
        }
        if let Some(ref creator) = filter.creator {
            param_values.push(Box::new(creator.clone()));
            sql.push_str(&format!(" AND creator = ?{}", param_values.len()));
        }
        if let Some(ref assignee) = filter.assignee {
            param_values.push(Box::new(assignee.clone()));
            sql.push_str(&format!(" AND assignee = ?{}", param_values.len()));
        }
        if let Some(ref tag) = filter.tag {
            param_values.push(Box::new(tag.clone()));
            sql.push_str(&format!(
                " AND id IN (SELECT ticket_id FROM ticket_tags WHERE tag = ?{})",
                param_values.len()
            ));
        }
        if let Some(project_id) = filter.project_id {
            param_values.push(Box::new(project_id));
            sql.push_str(&format!(" AND project_id = ?{}", param_values.len()));
        }

        sql.push_str(" ORDER BY id ASC");

        let params_refs: Vec<&dyn rusqlite::types::ToSql> =
            param_values.iter().map(|b| b.as_ref()).collect();

        let mut stmt = self.conn.prepare(&sql)?;
        let mut tickets = stmt
            .query_map(params_refs.as_slice(), |row| Self::row_to_ticket(row))?
            .collect::<Result<Vec<_>, _>>()?;

        self.load_tags_for_tickets(&mut tickets)?;
        Ok(tickets)
    }

    fn update_ticket_state(
        &self,
        id: i64,
        state: TicketState,
        claimed_by: Option<&str>,
    ) -> Result<Ticket, TicketError> {
        let now = Utc::now().to_rfc3339();
        let rows = self.conn.execute(
            "UPDATE tickets SET state = ?1, claimed_by = ?2, updated_at = ?3 WHERE id = ?4",
            params![state.as_str(), claimed_by, now, id],
        )?;
        if rows == 0 {
            return Err(TicketError::NotFound(id));
        }
        self.get_ticket(id)
    }

    fn update_ticket_fields(
        &self,
        id: i64,
        title: Option<&str>,
        description: Option<&str>,
        priority: Option<&str>,
        ticket_type: Option<&str>,
    ) -> Result<Ticket, TicketError> {
        let now = Utc::now().to_rfc3339();
        let mut sets = vec!["updated_at = ?1"];
        let mut param_values: Vec<Box<dyn rusqlite::types::ToSql>> = vec![Box::new(now)];

        if let Some(t) = title {
            param_values.push(Box::new(t.to_string()));
            sets.push("title = ?");
        }
        if let Some(d) = description {
            param_values.push(Box::new(d.to_string()));
            sets.push("description = ?");
        }
        if let Some(p) = priority {
            param_values.push(Box::new(p.to_string()));
            sets.push("priority = ?");
        }
        if let Some(tt) = ticket_type {
            param_values.push(Box::new(tt.to_string()));
            sets.push("ticket_type = ?");
        }

        // Rebuild with correct parameter indices
        let mut numbered_sets = Vec::new();
        numbered_sets.push("updated_at = ?1".to_string());
        for (i, set) in sets.iter().skip(1).enumerate() {
            let parts: Vec<&str> = set.split(" = ?").collect();
            numbered_sets.push(format!("{} = ?{}", parts[0], i + 2));
        }

        let sql = format!(
            "UPDATE tickets SET {} WHERE id = ?{}",
            numbered_sets.join(", "),
            param_values.len() + 1
        );
        param_values.push(Box::new(id));

        let params_refs: Vec<&dyn rusqlite::types::ToSql> =
            param_values.iter().map(|b| b.as_ref()).collect();

        let rows = self.conn.execute(&sql, params_refs.as_slice())?;
        if rows == 0 {
            return Err(TicketError::NotFound(id));
        }
        self.get_ticket(id)
    }

    fn delete_ticket(&self, id: i64) -> Result<(), TicketError> {
        // Delete related data first (foreign keys)
        self.conn.execute("DELETE FROM comments WHERE ticket_id = ?1", params![id])?;
        self.conn.execute("DELETE FROM ticket_tags WHERE ticket_id = ?1", params![id])?;
        self.conn.execute("DELETE FROM ticket_links WHERE source_id = ?1 OR target_id = ?1", params![id])?;
        self.conn.execute("DELETE FROM dependencies WHERE ticket_id = ?1 OR depends_on_id = ?1", params![id])?;
        self.conn.execute("DELETE FROM artifacts WHERE ticket_id = ?1", params![id])?;
        self.conn.execute("DELETE FROM history WHERE ticket_id = ?1", params![id])?;
        let rows = self.conn.execute("DELETE FROM tickets WHERE id = ?1", params![id])?;
        if rows == 0 {
            return Err(TicketError::NotFound(id));
        }
        Ok(())
    }

    fn mark_reopened(&self, id: i64) -> Result<(), TicketError> {
        let now = Utc::now().to_rfc3339();
        let rows = self.conn.execute(
            "UPDATE tickets SET reopened = 1, updated_at = ?1 WHERE id = ?2",
            params![now, id],
        )?;
        if rows == 0 {
            return Err(TicketError::NotFound(id));
        }
        Ok(())
    }

    fn set_verified_by(&self, id: i64, agent: &str) -> Result<(), TicketError> {
        let now = Utc::now().to_rfc3339();
        let rows = self.conn.execute(
            "UPDATE tickets SET verified_by = ?1, updated_at = ?2 WHERE id = ?3",
            params![agent, now, id],
        )?;
        if rows == 0 {
            return Err(TicketError::NotFound(id));
        }
        Ok(())
    }

    fn set_assignee(&self, id: i64, assignee: Option<&str>) -> Result<(), TicketError> {
        let now = Utc::now().to_rfc3339();
        let rows = self.conn.execute(
            "UPDATE tickets SET assignee = ?1, updated_at = ?2 WHERE id = ?3",
            params![assignee, now, id],
        )?;
        if rows == 0 {
            return Err(TicketError::NotFound(id));
        }
        Ok(())
    }

    fn update_context(
        &self,
        id: i64,
        context: &crate::core::ticket::TicketContext,
    ) -> Result<(), TicketError> {
        let now = Utc::now().to_rfc3339();
        let context_str = serde_json::to_string(context).unwrap();
        let rows = self.conn.execute(
            "UPDATE tickets SET context = ?1, updated_at = ?2 WHERE id = ?3",
            params![context_str, now, id],
        )?;
        if rows == 0 {
            return Err(TicketError::NotFound(id));
        }
        Ok(())
    }

    fn add_tag(&self, ticket_id: i64, tag: &str) -> Result<(), TicketError> {
        self.conn.execute(
            "INSERT OR IGNORE INTO ticket_tags (ticket_id, tag) VALUES (?1, ?2)",
            params![ticket_id, tag],
        )?;
        Ok(())
    }

    fn remove_tag(&self, ticket_id: i64, tag: &str) -> Result<(), TicketError> {
        self.conn.execute(
            "DELETE FROM ticket_tags WHERE ticket_id = ?1 AND tag = ?2",
            params![ticket_id, tag],
        )?;
        Ok(())
    }

    fn get_tags(&self, ticket_id: i64) -> Result<Vec<String>, TicketError> {
        let mut stmt = self
            .conn
            .prepare("SELECT tag FROM ticket_tags WHERE ticket_id = ?1 ORDER BY tag")?;
        let tags = stmt
            .query_map(params![ticket_id], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(tags)
    }

    fn get_children(&self, parent_id: i64) -> Result<Vec<Ticket>, TicketError> {
        let mut stmt = self
            .conn
            .prepare("SELECT * FROM tickets WHERE parent_id = ?1 ORDER BY id ASC")?;
        let mut tickets = stmt
            .query_map(params![parent_id], |row| Self::row_to_ticket(row))?
            .collect::<Result<Vec<_>, _>>()?;
        self.load_tags_for_tickets(&mut tickets)?;
        Ok(tickets)
    }

    fn get_subtree(&self, root_id: i64) -> Result<Vec<Ticket>, TicketError> {
        let mut stmt = self.conn.prepare(
            "WITH RECURSIVE subtree(id) AS (
                SELECT id FROM tickets WHERE parent_id = ?1
                UNION ALL
                SELECT t.id FROM tickets t JOIN subtree s ON t.parent_id = s.id
            )
            SELECT t.* FROM tickets t JOIN subtree s ON t.id = s.id ORDER BY t.id ASC",
        )?;
        let mut tickets = stmt
            .query_map(params![root_id], |row| Self::row_to_ticket(row))?
            .collect::<Result<Vec<_>, _>>()?;
        self.load_tags_for_tickets(&mut tickets)?;
        Ok(tickets)
    }

    fn add_dependency(&self, ticket_id: i64, depends_on_id: i64) -> Result<(), TicketError> {
        self.conn.execute(
            "INSERT OR IGNORE INTO dependencies (ticket_id, depends_on_id) VALUES (?1, ?2)",
            params![ticket_id, depends_on_id],
        )?;
        Ok(())
    }

    fn get_dependencies(&self, ticket_id: i64) -> Result<Vec<i64>, TicketError> {
        let mut stmt = self
            .conn
            .prepare("SELECT depends_on_id FROM dependencies WHERE ticket_id = ?1")?;
        let ids = stmt
            .query_map(params![ticket_id], |row| row.get(0))?
            .collect::<Result<Vec<i64>, _>>()?;
        Ok(ids)
    }

    fn add_link(&self, source_id: i64, target_id: i64, link_type: &str) -> Result<(), TicketError> {
        self.conn.execute(
            "INSERT OR IGNORE INTO ticket_links (source_id, target_id, link_type) VALUES (?1, ?2, ?3)",
            params![source_id, target_id, link_type],
        )?;
        Ok(())
    }

    fn remove_link(&self, source_id: i64, target_id: i64, link_type: &str) -> Result<(), TicketError> {
        self.conn.execute(
            "DELETE FROM ticket_links WHERE source_id = ?1 AND target_id = ?2 AND link_type = ?3",
            params![source_id, target_id, link_type],
        )?;
        Ok(())
    }

    fn get_links(&self, ticket_id: i64) -> Result<Vec<TicketLink>, TicketError> {
        let mut stmt = self.conn.prepare(
            "SELECT source_id, target_id, link_type FROM ticket_links
             WHERE source_id = ?1 OR target_id = ?1
             ORDER BY source_id, target_id",
        )?;
        let links = stmt
            .query_map(params![ticket_id], |row| {
                Ok(TicketLink {
                    source_id: row.get(0)?,
                    target_id: row.get(1)?,
                    link_type: row.get(2)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(links)
    }

    fn append_history(&self, event: NewHistoryEvent) -> Result<HistoryEvent, TicketError> {
        let now = Utc::now().to_rfc3339();
        let data_str = event
            .data
            .as_ref()
            .map(|v| serde_json::to_string(v).unwrap());

        self.conn.execute(
            "INSERT INTO history (ticket_id, event_type, agent_id, from_state, to_state, reason, data, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                event.ticket_id,
                event.event_type,
                event.agent_id,
                event.from_state,
                event.to_state,
                event.reason,
                data_str,
                now,
            ],
        )?;

        let id = self.conn.last_insert_rowid();
        let created_at = chrono::DateTime::parse_from_rfc3339(&now)
            .map(|dt| dt.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now());

        Ok(HistoryEvent {
            id,
            ticket_id: event.ticket_id,
            event_type: event.event_type,
            agent_id: event.agent_id,
            from_state: event.from_state,
            to_state: event.to_state,
            reason: event.reason,
            data: event.data,
            created_at,
        })
    }

    fn get_history(&self, ticket_id: i64) -> Result<Vec<HistoryEvent>, TicketError> {
        let mut stmt = self.conn.prepare(
            "SELECT * FROM history WHERE ticket_id = ?1 ORDER BY id ASC",
        )?;
        let events = stmt
            .query_map(params![ticket_id], |row| {
                let data_str: Option<String> = row.get("data")?;
                let created_at_str: String = row.get("created_at")?;
                Ok(HistoryEvent {
                    id: row.get("id")?,
                    ticket_id: row.get("ticket_id")?,
                    event_type: row.get("event_type")?,
                    agent_id: row.get("agent_id")?,
                    from_state: row.get("from_state")?,
                    to_state: row.get("to_state")?,
                    reason: row.get("reason")?,
                    data: data_str.and_then(|s| serde_json::from_str(&s).ok()),
                    created_at: chrono::DateTime::parse_from_rfc3339(&created_at_str)
                        .map(|dt| dt.with_timezone(&Utc))
                        .unwrap_or_else(|_| Utc::now()),
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(events)
    }

    fn add_artifact(
        &self,
        ticket_id: i64,
        kind: &str,
        content: &str,
        agent_id: &str,
    ) -> Result<i64, TicketError> {
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO artifacts (ticket_id, kind, content, agent_id, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![ticket_id, kind, content, agent_id, now],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    fn add_comment(
        &self,
        ticket_id: i64,
        agent_id: &str,
        content: &str,
    ) -> Result<Comment, TicketError> {
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO comments (ticket_id, agent_id, content, created_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![ticket_id, agent_id, content, now],
        )?;
        let id = self.conn.last_insert_rowid();
        let created_at = chrono::DateTime::parse_from_rfc3339(&now)
            .map(|dt| dt.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now());
        Ok(Comment {
            id,
            ticket_id,
            agent_id: agent_id.into(),
            content: content.into(),
            created_at,
        })
    }

    fn create_project(&self, new_project: NewProject) -> Result<Project, TicketError> {
        let now = Utc::now().to_rfc3339();
        let description = new_project.description.unwrap_or_default();
        self.conn.execute(
            "INSERT INTO projects (name, description, parent_id, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![new_project.name, description, new_project.parent_id, now, now],
        )?;
        let id = self.conn.last_insert_rowid();
        self.get_project(id)
    }

    fn get_project(&self, id: i64) -> Result<Project, TicketError> {
        self.conn
            .query_row("SELECT * FROM projects WHERE id = ?1", params![id], |row| {
                let created_at_str: String = row.get("created_at")?;
                let updated_at_str: String = row.get("updated_at")?;
                Ok(Project {
                    id: row.get("id")?,
                    name: row.get("name")?,
                    description: row.get("description")?,
                    parent_id: row.get("parent_id")?,
                    created_at: chrono::DateTime::parse_from_rfc3339(&created_at_str)
                        .map(|dt| dt.with_timezone(&Utc))
                        .unwrap_or_else(|_| Utc::now()),
                    updated_at: chrono::DateTime::parse_from_rfc3339(&updated_at_str)
                        .map(|dt| dt.with_timezone(&Utc))
                        .unwrap_or_else(|_| Utc::now()),
                })
            })
            .map_err(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => TicketError::ProjectNotFound(id),
                other => TicketError::Storage(other),
            })
    }

    fn get_project_by_name(&self, name: &str) -> Result<Project, TicketError> {
        self.conn
            .query_row("SELECT * FROM projects WHERE name = ?1", params![name], |row| {
                let created_at_str: String = row.get("created_at")?;
                let updated_at_str: String = row.get("updated_at")?;
                Ok(Project {
                    id: row.get("id")?,
                    name: row.get("name")?,
                    description: row.get("description")?,
                    parent_id: row.get("parent_id")?,
                    created_at: chrono::DateTime::parse_from_rfc3339(&created_at_str)
                        .map(|dt| dt.with_timezone(&Utc))
                        .unwrap_or_else(|_| Utc::now()),
                    updated_at: chrono::DateTime::parse_from_rfc3339(&updated_at_str)
                        .map(|dt| dt.with_timezone(&Utc))
                        .unwrap_or_else(|_| Utc::now()),
                })
            })
            .map_err(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => TicketError::ProjectNameNotFound(name.into()),
                other => TicketError::Storage(other),
            })
    }

    fn list_projects(&self) -> Result<Vec<Project>, TicketError> {
        let mut stmt = self.conn.prepare("SELECT * FROM projects ORDER BY id ASC")?;
        let projects = stmt
            .query_map([], |row| {
                let created_at_str: String = row.get("created_at")?;
                let updated_at_str: String = row.get("updated_at")?;
                Ok(Project {
                    id: row.get("id")?,
                    name: row.get("name")?,
                    description: row.get("description")?,
                    parent_id: row.get("parent_id")?,
                    created_at: chrono::DateTime::parse_from_rfc3339(&created_at_str)
                        .map(|dt| dt.with_timezone(&Utc))
                        .unwrap_or_else(|_| Utc::now()),
                    updated_at: chrono::DateTime::parse_from_rfc3339(&updated_at_str)
                        .map(|dt| dt.with_timezone(&Utc))
                        .unwrap_or_else(|_| Utc::now()),
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(projects)
    }

    fn set_ticket_project(&self, ticket_id: i64, project_id: Option<i64>) -> Result<(), TicketError> {
        let now = Utc::now().to_rfc3339();
        let rows = self.conn.execute(
            "UPDATE tickets SET project_id = ?1, updated_at = ?2 WHERE id = ?3",
            params![project_id, now, ticket_id],
        )?;
        if rows == 0 {
            return Err(TicketError::NotFound(ticket_id));
        }
        Ok(())
    }

    fn get_comments(&self, ticket_id: i64) -> Result<Vec<Comment>, TicketError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, ticket_id, agent_id, content, created_at FROM comments WHERE ticket_id = ?1 ORDER BY id ASC",
        )?;
        let comments = stmt
            .query_map(params![ticket_id], |row| {
                let created_at_str: String = row.get(4)?;
                Ok(Comment {
                    id: row.get(0)?,
                    ticket_id: row.get(1)?,
                    agent_id: row.get(2)?,
                    content: row.get(3)?,
                    created_at: chrono::DateTime::parse_from_rfc3339(&created_at_str)
                        .map(|dt| dt.with_timezone(&Utc))
                        .unwrap_or_else(|_| Utc::now()),
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(comments)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::service::TicketService;
    use crate::core::ticket::TicketFilter;

    fn test_service() -> TicketService<SqliteStorage> {
        let storage = SqliteStorage::open_in_memory().unwrap();
        TicketService::new(storage)
    }

    #[test]
    fn full_lifecycle() {
        let svc = test_service();

        // Create
        let t = svc
            .create_ticket(NewTicket {
                title: "Fix bug".into(),
                description: Some("A nasty bug".into()),
                ticket_type: None,
                priority: None,
                creator: "agent-1".into(),
                assignee: None,
                parent_id: None,
                project_id: None,
                requires_validation: false,
                context: None,
            })
            .unwrap();
        assert_eq!(t.state, TicketState::Open);
        assert_eq!(t.id, 1);

        // Claim
        let t = svc.claim_ticket(1, "agent-1").unwrap();
        assert_eq!(t.state, TicketState::Claimed);
        assert_eq!(t.claimed_by.as_deref(), Some("agent-1"));

        // Transition to in_progress
        let t = svc
            .transition_ticket(1, TicketState::InProgress, "agent-1", None)
            .unwrap();
        assert_eq!(t.state, TicketState::InProgress);

        // Transition to review
        let t = svc
            .transition_ticket(1, TicketState::Review, "agent-1", None)
            .unwrap();
        assert_eq!(t.state, TicketState::Review);

        // Transition to done
        let t = svc
            .transition_ticket(1, TicketState::Done, "agent-1", None)
            .unwrap();
        assert_eq!(t.state, TicketState::Done);

        // History should have 5 entries
        let history = svc.get_history(1).unwrap();
        assert_eq!(history.len(), 5);
    }

    #[test]
    fn no_ownership_enforcement() {
        let svc = test_service();
        svc.create_ticket(NewTicket {
            title: "Test".into(),
            description: None,
            ticket_type: None,
            priority: None,
            creator: "agent-1".into(),
            assignee: None,
            parent_id: None,
            project_id: None,
            requires_validation: false,
            context: None,
        })
        .unwrap();

        svc.claim_ticket(1, "agent-1").unwrap();

        // agent-2 CAN transition a ticket claimed by agent-1 (ownership not enforced)
        let t = svc
            .transition_ticket(1, TicketState::InProgress, "agent-2", None)
            .unwrap();
        assert_eq!(t.state, TicketState::InProgress);
    }

    #[test]
    fn reopen_from_done() {
        let svc = test_service();
        svc.create_ticket(NewTicket {
            title: "T".into(),
            description: None,
            ticket_type: None,
            priority: None,
            creator: "a".into(),
            assignee: None,
            parent_id: None,
            project_id: None,
            requires_validation: false,
            context: None,
        })
        .unwrap();

        // Move to done
        svc.claim_ticket(1, "a").unwrap();
        svc.transition_ticket(1, TicketState::InProgress, "a", None).unwrap();
        svc.transition_ticket(1, TicketState::Review, "a", None).unwrap();
        svc.transition_ticket(1, TicketState::Done, "a", None).unwrap();

        // Reopen
        let t = svc.transition_ticket(1, TicketState::Open, "a", Some("needs more work")).unwrap();
        assert_eq!(t.state, TicketState::Open);
        assert!(t.reopened);
        assert_eq!(t.claimed_by, None);
    }

    #[test]
    fn reopen_from_failed() {
        let svc = test_service();
        svc.create_ticket(NewTicket {
            title: "T".into(),
            description: None,
            ticket_type: None,
            priority: None,
            creator: "a".into(),
            assignee: None,
            parent_id: None,
            project_id: None,
            requires_validation: false,
            context: None,
        })
        .unwrap();

        // Move to failed (requires reason)
        svc.claim_ticket(1, "a").unwrap();
        svc.transition_ticket(1, TicketState::InProgress, "a", None).unwrap();
        svc.transition_ticket(1, TicketState::Review, "a", None).unwrap();
        svc.transition_ticket(1, TicketState::Failed, "a", Some("tests failed")).unwrap();

        // Reopen
        let t = svc.transition_ticket(1, TicketState::Open, "a", Some("retrying")).unwrap();
        assert_eq!(t.state, TicketState::Open);
        assert!(t.reopened);
    }

    #[test]
    fn fail_requires_reason() {
        let svc = test_service();
        svc.create_ticket(NewTicket {
            title: "T".into(),
            description: None,
            ticket_type: None,
            priority: None,
            creator: "a".into(),
            assignee: None,
            parent_id: None,
            project_id: None,
            requires_validation: false,
            context: None,
        })
        .unwrap();

        svc.claim_ticket(1, "a").unwrap();
        svc.transition_ticket(1, TicketState::InProgress, "a", None).unwrap();
        svc.transition_ticket(1, TicketState::Review, "a", None).unwrap();

        // Fail without reason should error
        let err = svc.transition_ticket(1, TicketState::Failed, "a", None).unwrap_err();
        assert!(matches!(err, TicketError::ReasonRequired));

        // Fail with reason should succeed
        let t = svc.transition_ticket(1, TicketState::Failed, "a", Some("tests failed")).unwrap();
        assert_eq!(t.state, TicketState::Failed);
    }

    #[test]
    fn dependency_blocking() {
        let svc = test_service();

        // Create two tickets
        svc.create_ticket(NewTicket {
            title: "Dep".into(),
            description: None,
            ticket_type: None,
            priority: None,
            creator: "a".into(),
            assignee: None,
            parent_id: None,
            project_id: None,
            requires_validation: false,
            context: None,
        })
        .unwrap();
        svc.create_ticket(NewTicket {
            title: "Main".into(),
            description: None,
            ticket_type: None,
            priority: None,
            creator: "a".into(),
            assignee: None,
            parent_id: None,
            project_id: None,
            requires_validation: false,
            context: None,
        })
        .unwrap();

        // ticket 2 depends on ticket 1
        svc.add_dependency(2, 1).unwrap();

        // Claim and try to move ticket 2 to in_progress (should fail)
        svc.claim_ticket(2, "a").unwrap();
        let err = svc
            .transition_ticket(2, TicketState::InProgress, "a", None)
            .unwrap_err();
        assert!(matches!(err, TicketError::DependencyBlocked(_)));

        // Complete ticket 1
        svc.claim_ticket(1, "a").unwrap();
        svc.transition_ticket(1, TicketState::InProgress, "a", None)
            .unwrap();
        svc.transition_ticket(1, TicketState::Review, "a", None)
            .unwrap();
        svc.transition_ticket(1, TicketState::Done, "a", None)
            .unwrap();

        // Now ticket 2 can proceed
        svc.transition_ticket(2, TicketState::InProgress, "a", None)
            .unwrap();
    }

    #[test]
    fn list_with_filters() {
        let svc = test_service();
        svc.create_ticket(NewTicket {
            title: "T1".into(),
            description: None,
            ticket_type: None,
            priority: Some(Priority::High),
            creator: "a".into(),
            assignee: None,
            parent_id: None,
            project_id: None,
            requires_validation: false,
            context: None,
        })
        .unwrap();
        svc.create_ticket(NewTicket {
            title: "T2".into(),
            description: None,
            ticket_type: None,
            priority: Some(Priority::Low),
            creator: "b".into(),
            assignee: None,
            parent_id: None,
            project_id: None,
            requires_validation: false,
            context: None,
        })
        .unwrap();

        let all = svc.list_tickets(TicketFilter::default()).unwrap();
        assert_eq!(all.len(), 2);

        let high = svc
            .list_tickets(TicketFilter {
                priority: Some(Priority::High),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(high.len(), 1);
        assert_eq!(high[0].title, "T1");
    }

    #[test]
    fn self_dependency_rejected() {
        let svc = test_service();
        svc.create_ticket(NewTicket {
            title: "T".into(),
            description: None,
            ticket_type: None,
            priority: None,
            creator: "a".into(),
            assignee: None,
            parent_id: None,
            project_id: None,
            requires_validation: false,
            context: None,
        })
        .unwrap();

        let err = svc.add_dependency(1, 1).unwrap_err();
        assert!(matches!(err, TicketError::SelfDependency(_)));
    }

    #[test]
    fn release_ticket() {
        let svc = test_service();
        svc.create_ticket(NewTicket {
            title: "T".into(),
            description: None,
            ticket_type: None,
            priority: None,
            creator: "a".into(),
            assignee: None,
            parent_id: None,
            project_id: None,
            requires_validation: false,
            context: None,
        })
        .unwrap();

        svc.claim_ticket(1, "a").unwrap();
        let t = svc.release_ticket(1, "a").unwrap();
        assert_eq!(t.state, TicketState::Open);
        assert_eq!(t.claimed_by, None);
    }

    #[test]
    fn context_append_only() {
        use crate::core::ticket::{CodeRef, Environment, TicketContext};

        let svc = test_service();
        svc.create_ticket(NewTicket {
            title: "T".into(),
            description: None,
            ticket_type: None,
            priority: None,
            creator: "a".into(),
            assignee: None,
            parent_id: None,
            project_id: None,
            requires_validation: false,
            context: None,
        })
        .unwrap();

        // First update: set code_refs and environment
        let ctx1 = TicketContext {
            code_refs: vec![CodeRef {
                path: "src/main.rs".into(),
                lines: Some("10-20".into()),
                commit: None,
                description: Some("entry point".into()),
            }],
            environment: Some(Environment {
                repo: Some("/repo".into()),
                branch: Some("main".into()),
                working_dir: None,
                tools: None,
            }),
            ..Default::default()
        };
        let t = svc.update_context(1, ctx1, "a").unwrap();
        assert!(t.context.is_some());
        let ctx = t.context.unwrap();
        assert_eq!(ctx.code_refs.len(), 1);
        assert!(ctx.environment.is_some());

        // Second update: append more code_refs
        let ctx2 = TicketContext {
            code_refs: vec![CodeRef {
                path: "src/lib.rs".into(),
                lines: None,
                commit: None,
                description: None,
            }],
            ..Default::default()
        };
        let t = svc.update_context(1, ctx2, "a").unwrap();
        let ctx = t.context.unwrap();
        assert_eq!(ctx.code_refs.len(), 2);
        assert!(ctx.environment.is_some()); // preserved from first update

        // Third update: try to overwrite environment (should fail)
        let ctx3 = TicketContext {
            environment: Some(Environment {
                repo: Some("/other".into()),
                branch: None,
                working_dir: None,
                tools: None,
            }),
            ..Default::default()
        };
        let err = svc.update_context(1, ctx3, "a").unwrap_err();
        assert!(matches!(err, TicketError::ContextImmutable(_)));
    }

    #[test]
    fn parent_child_hierarchy() {
        let svc = test_service();

        // Create parent
        let parent = svc
            .create_ticket(NewTicket {
                title: "Epic".into(),
                description: None,
                ticket_type: Some("epic".into()),
                priority: None,
                creator: "a".into(),
                assignee: None,
                parent_id: None,
                project_id: None,
                requires_validation: false,
                context: None,
            })
            .unwrap();

        // Create children
        svc.create_ticket(NewTicket {
            title: "Task 1".into(),
            description: None,
            ticket_type: None,
            priority: None,
            creator: "a".into(),
            assignee: None,
            parent_id: Some(parent.id),
            project_id: None,
            requires_validation: false,
            context: None,
        })
        .unwrap();
        svc.create_ticket(NewTicket {
            title: "Task 2".into(),
            description: None,
            ticket_type: None,
            priority: None,
            creator: "a".into(),
            assignee: None,
            parent_id: Some(parent.id),
            project_id: None,
            requires_validation: false,
            context: None,
        })
        .unwrap();

        // Create grandchild
        svc.create_ticket(NewTicket {
            title: "Subtask 1.1".into(),
            description: None,
            ticket_type: None,
            priority: None,
            creator: "a".into(),
            assignee: None,
            parent_id: Some(2), // child of Task 1
            project_id: None,
            requires_validation: false,
            context: None,
        })
        .unwrap();

        // Direct children
        let children = svc.get_children(parent.id).unwrap();
        assert_eq!(children.len(), 2);

        // Full subtree
        let subtree = svc.get_subtree(parent.id).unwrap();
        assert_eq!(subtree.len(), 3); // 2 children + 1 grandchild

        // Check parent_id is set
        assert_eq!(children[0].parent_id, Some(parent.id));
    }

    #[test]
    fn depth_limit() {
        let svc = test_service();

        // Create chain up to MAX_DEPTH
        let mut parent_id: Option<i64> = None;
        for i in 0..=5 {
            let result = svc.create_ticket(NewTicket {
                title: format!("Level {i}"),
                description: None,
                ticket_type: None,
                priority: None,
                creator: "a".into(),
                assignee: None,
                parent_id,
                project_id: None,
                requires_validation: false,
                context: None,
            });
            if i <= 5 {
                let t = result.unwrap();
                parent_id = Some(t.id);
            }
        }

        // One more should fail (depth 6, max is 5)
        let err = svc
            .create_ticket(NewTicket {
                title: "Too deep".into(),
                description: None,
                ticket_type: None,
                priority: None,
                creator: "a".into(),
                assignee: None,
                parent_id,
                project_id: None,
                requires_validation: false,
                context: None,
            })
            .unwrap_err();
        assert!(matches!(err, TicketError::MaxDepthExceeded(_)));
    }

    #[test]
    fn tags_and_filter() {
        let svc = test_service();
        svc.create_ticket(NewTicket {
            title: "T1".into(),
            description: None,
            ticket_type: None,
            priority: None,
            creator: "a".into(),
            assignee: None,
            parent_id: None,
            project_id: None,
            requires_validation: false,
            context: None,
        })
        .unwrap();
        svc.create_ticket(NewTicket {
            title: "T2".into(),
            description: None,
            ticket_type: None,
            priority: None,
            creator: "a".into(),
            assignee: None,
            parent_id: None,
            project_id: None,
            requires_validation: false,
            context: None,
        })
        .unwrap();

        // Add tags
        let t = svc.add_tag(1, "review:human", "a").unwrap();
        assert_eq!(t.tags, vec!["review:human"]);

        svc.add_tag(1, "urgent", "a").unwrap();
        svc.add_tag(2, "urgent", "a").unwrap();

        // Filter by tag
        let urgent = svc
            .list_tickets(TicketFilter {
                tag: Some("urgent".into()),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(urgent.len(), 2);

        let review = svc
            .list_tickets(TicketFilter {
                tag: Some("review:human".into()),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(review.len(), 1);
        assert_eq!(review[0].title, "T1");

        // Remove tag
        let t = svc.remove_tag(1, "urgent", "a").unwrap();
        assert_eq!(t.tags, vec!["review:human"]);
    }

    #[test]
    fn typed_links() {
        let svc = test_service();
        for title in ["A", "B", "C"] {
            svc.create_ticket(NewTicket {
                title: title.into(),
                description: None,
                ticket_type: None,
                priority: None,
                creator: "a".into(),
                assignee: None,
                parent_id: None,
                project_id: None,
                requires_validation: false,
                context: None,
            })
            .unwrap();
        }

        // Add links
        svc.add_link(1, 2, "blocks", "a").unwrap();
        svc.add_link(1, 3, "relates_to", "a").unwrap();
        svc.add_link(2, 3, "duplicates", "a").unwrap();

        // Get links for ticket 1
        let links = svc.get_links(1).unwrap();
        assert_eq!(links.len(), 2);
        assert!(links.iter().any(|l| l.target_id == 2 && l.link_type == "blocks"));
        assert!(links.iter().any(|l| l.target_id == 3 && l.link_type == "relates_to"));

        // Get links for ticket 3 (appears as target in two links)
        let links = svc.get_links(3).unwrap();
        assert_eq!(links.len(), 2);

        // Self-link rejected
        let err = svc.add_link(1, 1, "blocks", "a").unwrap_err();
        assert!(matches!(err, TicketError::SelfDependency(_)));
    }

    #[test]
    fn update_ticket_fields() {
        let svc = test_service();
        let t = svc
            .create_ticket(NewTicket {
                title: "Original".into(),
                description: Some("Old desc".into()),
                ticket_type: None,
                priority: None,
                creator: "a".into(),
                assignee: None,
                parent_id: None,
                project_id: None,
                requires_validation: false,
                context: None,
            })
            .unwrap();
        assert_eq!(t.title, "Original");

        // Update title only
        let t = svc.update_ticket(1, Some("Updated"), None, None, None, "a").unwrap();
        assert_eq!(t.title, "Updated");
        assert_eq!(t.description, "Old desc"); // preserved

        // Update priority and description
        let t = svc.update_ticket(1, None, Some("New desc"), Some("critical"), None, "a").unwrap();
        assert_eq!(t.description, "New desc");
        assert_eq!(t.priority, Priority::Critical);
        assert_eq!(t.title, "Updated"); // preserved
    }

    #[test]
    fn delete_ticket_basic() {
        let svc = test_service();
        svc.create_ticket(NewTicket {
            title: "Doomed".into(),
            description: None,
            ticket_type: None,
            priority: None,
            creator: "a".into(),
            assignee: None,
            parent_id: None,
            project_id: None,
            requires_validation: false,
            context: None,
        })
        .unwrap();

        svc.delete_ticket(1, "a").unwrap();
        let err = svc.get_ticket(1).unwrap_err();
        assert!(matches!(err, TicketError::NotFound(1)));
    }

    #[test]
    fn delete_ticket_with_children_blocked() {
        let svc = test_service();
        svc.create_ticket(NewTicket {
            title: "Parent".into(),
            description: None,
            ticket_type: None,
            priority: None,
            creator: "a".into(),
            assignee: None,
            parent_id: None,
            project_id: None,
            requires_validation: false,
            context: None,
        })
        .unwrap();
        svc.create_ticket(NewTicket {
            title: "Child".into(),
            description: None,
            ticket_type: None,
            priority: None,
            creator: "a".into(),
            assignee: None,
            parent_id: Some(1),
            project_id: None,
            requires_validation: false,
            context: None,
        })
        .unwrap();

        let err = svc.delete_ticket(1, "a").unwrap_err();
        assert!(matches!(err, TicketError::HasChildren(1)));
    }

    #[test]
    fn comments() {
        let svc = test_service();
        svc.create_ticket(NewTicket {
            title: "T".into(),
            description: None,
            ticket_type: None,
            priority: None,
            creator: "a".into(),
            assignee: None,
            parent_id: None,
            project_id: None,
            requires_validation: false,
            context: None,
        })
        .unwrap();

        // Add comments from different agents
        let c1 = svc.add_comment(1, "agent-1", "Started investigating").unwrap();
        assert_eq!(c1.id, 1);
        assert_eq!(c1.ticket_id, 1);
        assert_eq!(c1.agent_id, "agent-1");
        assert_eq!(c1.content, "Started investigating");

        let c2 = svc.add_comment(1, "agent-2", "Found the root cause").unwrap();
        assert_eq!(c2.id, 2);
        assert_eq!(c2.agent_id, "agent-2");

        // List comments
        let comments = svc.get_comments(1).unwrap();
        assert_eq!(comments.len(), 2);
        assert_eq!(comments[0].content, "Started investigating");
        assert_eq!(comments[1].content, "Found the root cause");

        // History should record comment_added events
        let history = svc.get_history(1).unwrap();
        let comment_events: Vec<_> = history
            .iter()
            .filter(|h| h.event_type == "comment_added")
            .collect();
        assert_eq!(comment_events.len(), 2);
    }

    #[test]
    fn attach_artifact() {
        let svc = test_service();
        svc.create_ticket(NewTicket {
            title: "T".into(),
            description: None,
            ticket_type: None,
            priority: None,
            creator: "a".into(),
            assignee: None,
            parent_id: None,
            project_id: None,
            requires_validation: false,
            context: None,
        })
        .unwrap();

        let id = svc.attach_artifact(1, "log", "some log output", "a").unwrap();
        assert_eq!(id, 1);
    }

    #[test]
    fn validation_required_blocks_done() {
        let svc = test_service();
        svc.create_ticket(NewTicket {
            title: "Needs validation".into(),
            description: None,
            ticket_type: None,
            priority: None,
            creator: "a".into(),
            assignee: None,
            parent_id: None,
            project_id: None,
            requires_validation: true,
            context: None,
        })
        .unwrap();

        // Move to review
        svc.claim_ticket(1, "a").unwrap();
        svc.transition_ticket(1, TicketState::InProgress, "a", None).unwrap();
        svc.transition_ticket(1, TicketState::Review, "a", None).unwrap();

        // review → done should fail (requires validation)
        let err = svc.transition_ticket(1, TicketState::Done, "a", None).unwrap_err();
        assert!(matches!(err, TicketError::ValidationRequired(1)));

        // review → verified should succeed
        let t = svc.transition_ticket(1, TicketState::Verified, "reviewer", None).unwrap();
        assert_eq!(t.state, TicketState::Verified);
        assert_eq!(t.verified_by.as_deref(), Some("reviewer"));

        // verified → done should succeed
        let t = svc.transition_ticket(1, TicketState::Done, "a", None).unwrap();
        assert_eq!(t.state, TicketState::Done);
    }

    #[test]
    fn no_validation_required_allows_done() {
        let svc = test_service();
        svc.create_ticket(NewTicket {
            title: "No validation needed".into(),
            description: None,
            ticket_type: None,
            priority: None,
            creator: "a".into(),
            assignee: None,
            parent_id: None,
            project_id: None,
            requires_validation: false,
            context: None,
        })
        .unwrap();

        svc.claim_ticket(1, "a").unwrap();
        svc.transition_ticket(1, TicketState::InProgress, "a", None).unwrap();
        svc.transition_ticket(1, TicketState::Review, "a", None).unwrap();

        // review → done should succeed (no validation required)
        let t = svc.transition_ticket(1, TicketState::Done, "a", None).unwrap();
        assert_eq!(t.state, TicketState::Done);
    }

    #[test]
    fn rejection_requires_reason() {
        let svc = test_service();
        svc.create_ticket(NewTicket {
            title: "T".into(),
            description: None,
            ticket_type: None,
            priority: None,
            creator: "a".into(),
            assignee: None,
            parent_id: None,
            project_id: None,
            requires_validation: false,
            context: None,
        })
        .unwrap();

        svc.claim_ticket(1, "a").unwrap();
        svc.transition_ticket(1, TicketState::InProgress, "a", None).unwrap();
        svc.transition_ticket(1, TicketState::Review, "a", None).unwrap();

        // review → claimed without reason should fail
        let err = svc.transition_ticket(1, TicketState::Claimed, "reviewer", None).unwrap_err();
        assert!(matches!(err, TicketError::RejectionReasonRequired));

        // review → claimed with reason should succeed
        let t = svc.transition_ticket(1, TicketState::Claimed, "reviewer", Some("needs fixes")).unwrap();
        assert_eq!(t.state, TicketState::Claimed);

        // Check history records rejection
        let history = svc.get_history(1).unwrap();
        let rejected = history.iter().find(|h| h.event_type == "rejected").unwrap();
        assert_eq!(rejected.reason.as_deref(), Some("needs fixes"));
    }

    #[test]
    fn mark_criterion_pass_fail() {
        use crate::core::ticket::{AcceptanceCriterion, TicketContext};

        let svc = test_service();
        svc.create_ticket(NewTicket {
            title: "T".into(),
            description: None,
            ticket_type: None,
            priority: None,
            creator: "a".into(),
            assignee: None,
            parent_id: None,
            project_id: None,
            requires_validation: false,
            context: None,
        })
        .unwrap();

        // Add acceptance criteria via context
        let ctx = TicketContext {
            acceptance_criteria: vec![
                AcceptanceCriterion { criterion: "Tests pass".into(), checkable: true, check_command: None, met: None },
                AcceptanceCriterion { criterion: "Docs updated".into(), checkable: false, check_command: None, met: None },
            ],
            ..Default::default()
        };
        svc.update_context(1, ctx, "a").unwrap();

        // Mark first criterion as met
        let t = svc.mark_criterion(1, 0, true, "reviewer").unwrap();
        let ac = &t.context.as_ref().unwrap().acceptance_criteria;
        assert_eq!(ac[0].met, Some(true));
        assert_eq!(ac[1].met, None);

        // Mark second criterion as not met
        let t = svc.mark_criterion(1, 1, false, "reviewer").unwrap();
        let ac = &t.context.as_ref().unwrap().acceptance_criteria;
        assert_eq!(ac[0].met, Some(true));
        assert_eq!(ac[1].met, Some(false));

        // Out of range should error
        let err = svc.mark_criterion(1, 5, true, "a").unwrap_err();
        assert!(matches!(err, TicketError::ContextImmutable(_)));
    }

    #[test]
    fn verified_to_blocked_and_back() {
        let svc = test_service();
        svc.create_ticket(NewTicket {
            title: "T".into(),
            description: None,
            ticket_type: None,
            priority: None,
            creator: "a".into(),
            assignee: None,
            parent_id: None,
            project_id: None,
            requires_validation: true,
            context: None,
        })
        .unwrap();

        svc.claim_ticket(1, "a").unwrap();
        svc.transition_ticket(1, TicketState::InProgress, "a", None).unwrap();
        svc.transition_ticket(1, TicketState::Review, "a", None).unwrap();
        svc.transition_ticket(1, TicketState::Verified, "reviewer", None).unwrap();

        // verified → blocked
        let t = svc.transition_ticket(1, TicketState::Blocked, "a", Some("external dep")).unwrap();
        assert_eq!(t.state, TicketState::Blocked);

        // blocked → claimed
        let t = svc.claim_ticket(1, "a").unwrap();
        assert_eq!(t.state, TicketState::Claimed);
    }
}
