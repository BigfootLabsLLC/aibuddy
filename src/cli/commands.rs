use anyhow::Result;

use crate::core::project::NewProject;
use crate::core::service::TicketService;
use crate::core::ticket::{NewTicket, TicketContext, TicketFilter, TicketState};
use crate::identity::resolve_agent_with_profile;
use crate::storage::sqlite::SqliteStorage;

use super::Command;

pub fn run(db: Option<String>, profile: Option<String>, command: Command) -> Result<()> {
    let db_path =
        db.unwrap_or_else(|| std::env::var("AIBUDDY_DB").unwrap_or_else(|_| "aibuddy.db".into()));

    let storage = SqliteStorage::open(&db_path)?;
    let service = TicketService::new(storage);

    match command {
        Command::Create {
            title,
            description,
            ticket_type,
            priority,
            creator,
            assignee,
            parent,
            project,
            requires_validation,
        } => {
            let creator = resolve_agent_with_profile(creator.as_deref(), profile.as_deref())?;
            let project_id = resolve_project_id(&service, project.as_deref())?;
            let ticket = service.create_ticket(NewTicket {
                title,
                description,
                ticket_type,
                priority: priority
                    .map(|p| p.parse().map_err(|e: String| anyhow::anyhow!(e)))
                    .transpose()?,
                creator,
                assignee,
                parent_id: parent,
                project_id,
                requires_validation,
                context: None,
            })?;
            println!("{}", serde_json::to_string_pretty(&ticket)?);
        }
        Command::List {
            state,
            priority,
            claimed_by,
            creator,
            assignee,
            tag,
            project,
            brief,
        } => {
            let project_id = resolve_project_id(&service, project.as_deref())?;
            let filter = TicketFilter {
                state: state
                    .map(|s| s.parse().map_err(|e: String| anyhow::anyhow!(e)))
                    .transpose()?,
                priority: priority
                    .map(|p| p.parse().map_err(|e: String| anyhow::anyhow!(e)))
                    .transpose()?,
                claimed_by,
                assignee,
                creator,
                tag,
                project_id,
            };
            let tickets = service.list_tickets(filter)?;
            if brief {
                let brief_tickets: Vec<_> = tickets
                    .iter()
                    .map(|t| {
                        let deps = service.get_dependencies(t.id).unwrap_or_default();
                        brief_ticket(t, deps)
                    })
                    .collect();
                println!("{}", serde_json::to_string_pretty(&brief_tickets)?);
            } else {
                println!("{}", serde_json::to_string_pretty(&tickets)?);
            }
        }
        Command::Update {
            id,
            title,
            description,
            priority,
            ticket_type,
            agent,
        } => {
            let agent = resolve_agent_with_profile(agent.as_deref(), profile.as_deref())?;
            let ticket = service.update_ticket(
                id,
                title.as_deref(),
                description.as_deref(),
                priority.as_deref(),
                ticket_type.as_deref(),
                &agent,
            )?;
            println!("{}", serde_json::to_string_pretty(&ticket)?);
        }
        Command::Delete { id, agent } => {
            let agent = resolve_agent_with_profile(agent.as_deref(), profile.as_deref())?;
            service.delete_ticket(id, &agent)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "deleted": id,
                }))?
            );
        }
        Command::Get { id, brief } => {
            let ticket = service.get_ticket(id)?;
            if brief {
                let deps = service.get_dependencies(id).unwrap_or_default();
                println!("{}", serde_json::to_string_pretty(&brief_ticket(&ticket, deps))?);
            } else {
                println!("{}", serde_json::to_string_pretty(&ticket)?);
            }
        }
        Command::Claim { id, agent } => {
            let agent = resolve_agent_with_profile(agent.as_deref(), profile.as_deref())?;
            let ticket = service.claim_ticket(id, &agent)?;
            println!("{}", serde_json::to_string_pretty(&ticket)?);
        }
        Command::Release { id, agent } => {
            let agent = resolve_agent_with_profile(agent.as_deref(), profile.as_deref())?;
            let ticket = service.release_ticket(id, &agent)?;
            println!("{}", serde_json::to_string_pretty(&ticket)?);
        }
        Command::Transition {
            id,
            to,
            agent,
            reason,
        } => {
            let agent = resolve_agent_with_profile(agent.as_deref(), profile.as_deref())?;
            let to_state: TicketState =
                to.parse().map_err(|e: String| anyhow::anyhow!(e))?;
            let ticket = service.transition_ticket(id, to_state, &agent, reason.as_deref())?;
            println!("{}", serde_json::to_string_pretty(&ticket)?);
        }
        Command::Attach {
            id,
            kind,
            content,
            agent,
        } => {
            let agent = resolve_agent_with_profile(agent.as_deref(), profile.as_deref())?;
            let artifact_id = service.attach_artifact(id, &kind, &content, &agent)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "artifact_id": artifact_id,
                    "ticket_id": id,
                }))?
            );
        }
        Command::Link {
            id,
            target,
            link_type,
            agent,
        } => {
            let agent = resolve_agent_with_profile(agent.as_deref(), profile.as_deref())?;
            let links = service.add_link(id, target, &link_type, &agent)?;
            println!("{}", serde_json::to_string_pretty(&links)?);
        }
        Command::Unlink {
            id,
            target,
            link_type,
            agent,
        } => {
            let agent = resolve_agent_with_profile(agent.as_deref(), profile.as_deref())?;
            let links = service.remove_link(id, target, &link_type, &agent)?;
            println!("{}", serde_json::to_string_pretty(&links)?);
        }
        Command::Links { id } => {
            let links = service.get_links(id)?;
            println!("{}", serde_json::to_string_pretty(&links)?);
        }
        Command::Depend {
            id,
            depends_on,
        } => {
            service.add_dependency(id, depends_on)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "ticket_id": id,
                    "depends_on": depends_on,
                }))?
            );
        }
        Command::Assign { id, to, agent } => {
            let agent = resolve_agent_with_profile(agent.as_deref(), profile.as_deref())?;
            let ticket = service.assign_ticket(id, to.as_deref(), &agent)?;
            println!("{}", serde_json::to_string_pretty(&ticket)?);
        }
        Command::AddTag { id, tag, agent } => {
            let agent = resolve_agent_with_profile(agent.as_deref(), profile.as_deref())?;
            let ticket = service.add_tag(id, &tag, &agent)?;
            println!("{}", serde_json::to_string_pretty(&ticket)?);
        }
        Command::RemoveTag { id, tag, agent } => {
            let agent = resolve_agent_with_profile(agent.as_deref(), profile.as_deref())?;
            let ticket = service.remove_tag(id, &tag, &agent)?;
            println!("{}", serde_json::to_string_pretty(&ticket)?);
        }
        Command::Children {
            id,
            recursive,
            brief,
        } => {
            let tickets = if recursive {
                service.get_subtree(id)?
            } else {
                service.get_children(id)?
            };
            if brief {
                let brief_tickets: Vec<_> = tickets
                    .iter()
                    .map(|t| {
                        let deps = service.get_dependencies(t.id).unwrap_or_default();
                        brief_ticket(t, deps)
                    })
                    .collect();
                println!("{}", serde_json::to_string_pretty(&brief_tickets)?);
            } else {
                println!("{}", serde_json::to_string_pretty(&tickets)?);
            }
        }
        Command::UpdateContext {
            id,
            context,
            agent,
        } => {
            let agent = resolve_agent_with_profile(agent.as_deref(), profile.as_deref())?;
            let ctx: TicketContext =
                serde_json::from_str(&context).map_err(|e| anyhow::anyhow!("invalid context JSON: {e}"))?;
            let ticket = service.update_context(id, ctx, &agent)?;
            println!("{}", serde_json::to_string_pretty(&ticket)?);
        }
        Command::Comment { id, content, agent } => {
            let agent = resolve_agent_with_profile(agent.as_deref(), profile.as_deref())?;
            let comment = service.add_comment(id, &agent, &content)?;
            println!("{}", serde_json::to_string_pretty(&comment)?);
        }
        Command::Comments { id } => {
            let comments = service.get_comments(id)?;
            println!("{}", serde_json::to_string_pretty(&comments)?);
        }
        Command::MarkCriterion {
            id,
            index,
            met,
            agent,
        } => {
            let agent = resolve_agent_with_profile(agent.as_deref(), profile.as_deref())?;
            let met_bool = met.parse::<bool>().map_err(|_| anyhow::anyhow!("--met must be 'true' or 'false'"))?;
            let ticket = service.mark_criterion(id, index, met_bool, &agent)?;
            println!("{}", serde_json::to_string_pretty(&ticket)?);
        }
        Command::History { id } => {
            let events = service.get_history(id)?;
            println!("{}", serde_json::to_string_pretty(&events)?);
        }
        Command::CreateProject {
            name,
            description,
            parent,
        } => {
            let project = service.create_project(NewProject {
                name,
                description,
                parent_id: parent,
            })?;
            println!("{}", serde_json::to_string_pretty(&project)?);
        }
        Command::ListProjects => {
            let projects = service.list_projects()?;
            println!("{}", serde_json::to_string_pretty(&projects)?);
        }
        Command::SetProject { id, project, agent } => {
            let agent = resolve_agent_with_profile(agent.as_deref(), profile.as_deref())?;
            let project_id = resolve_project_id(&service, project.as_deref())?;
            let ticket = service.set_ticket_project(id, project_id, &agent)?;
            println!("{}", serde_json::to_string_pretty(&ticket)?);
        }
        Command::ServeMcp | Command::Serve { .. } | Command::Init { .. } | Command::InitAi => {
            // Handled in main.rs before this function
            unreachable!("handled in main");
        }
    }

    Ok(())
}

/// Resolve a project specifier (ID or name) to a project ID.
fn resolve_project_id(
    service: &TicketService<SqliteStorage>,
    project: Option<&str>,
) -> Result<Option<i64>> {
    match project {
        None => Ok(None),
        Some(s) => {
            // Try parsing as ID first
            if let Ok(id) = s.parse::<i64>() {
                // Verify project exists
                service.get_project(id)?;
                Ok(Some(id))
            } else {
                // Try by name
                let p = service.get_project_by_name(s)?;
                Ok(Some(p.id))
            }
        }
    }
}

pub fn ai_instructions_snippet() -> &'static str {
    r#"## Work Tracking with aibuddy

**Always use aibuddy tickets to track your work.** This project uses aibuddy for
durable, structured work tracking. Do not rely on chat memory — use the ticket system.

### Setup

Set your database path (adjust if needed):
```bash
export AIBUDDY_DB=~/.config/aibuddy/aibuddy.db
```

### Workflow

1. **Before starting work**, list open tickets:
   ```bash
   aibuddy list --brief
   ```

2. **Claim and start** a ticket when you begin work:
   ```bash
   aibuddy claim <id> --agent <your-name>
   aibuddy transition <id> --to in_progress --agent <your-name>
   ```

3. **Transition to review** when work is complete:
   ```bash
   aibuddy transition <id> --to review --agent <your-name>
   ```

4. **Create new tickets** when you discover additional work:
   ```bash
   aibuddy create --title "Description of work" --creator <your-name>
   ```

5. **Add comments** to share context with other agents:
   ```bash
   aibuddy comment <id> --content "Status update or notes" --agent <your-name>
   ```

### Rules

- Always check `aibuddy list --brief` at the start of a session
- Claim tickets before working on them
- Never skip straight to done — go through in_progress and review
- Create tickets for work you discover but won't do immediately
- Use `aibuddy children <id> --brief` to check subtask progress
- Add dependencies with `aibuddy depend <id> --depends-on <other-id>`
- The web dashboard at `./start-web.sh` shows live ticket status for humans
"#
}

fn brief_ticket(t: &crate::core::ticket::Ticket, depends_on: Vec<i64>) -> serde_json::Value {
    let mut v = serde_json::json!({
        "id": t.id,
        "title": t.title,
        "state": t.state,
        "priority": t.priority,
        "claimed_by": t.claimed_by,
    });
    if let Some(pid) = t.parent_id {
        v["parent_id"] = serde_json::json!(pid);
    }
    if !depends_on.is_empty() {
        v["depends_on"] = serde_json::json!(depends_on);
    }
    v
}
