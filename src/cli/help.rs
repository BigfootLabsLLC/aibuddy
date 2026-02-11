use serde_json::json;

const SCHEMA_VERSION: &str = "0.1";

/// Print the short banner shown by default --help
pub fn print_banner() {
    println!("aibuddy — machine-native ticket system for AI agent coordination");
    println!();
    println!("Usage:");
    println!("  aibuddy --human-help          Formatted documentation for humans");
    println!("  aibuddy --ai-help             Structured JSON reference for AI agents");
    println!("  aibuddy --ai-help <section>   Detail for a specific section or command");
    println!();
    println!("Sections: commands, state-machine, concepts");
    println!("Commands: init, init-claude, create, list, get, update, delete, claim, release, transition, attach, depend, link, unlink, links, assign, add-tag, remove-tag, children, update-context, mark-criterion, comment, comments, history, create-project, list-projects, set-project, serve-mcp, serve");
}

/// Print the progressive AI help JSON. If section is None, print the TOC.
pub fn print_ai_help(section: Option<&str>) {
    match section {
        None => print_ai_toc(),
        Some(s) => print_ai_section(s),
    }
}

fn print_ai_toc() {
    let toc = json!({
        "schema_version": SCHEMA_VERSION,
        "tool": "aibuddy",
        "description": "Machine-native ticket system for AI agent coordination",
        "sections": ["commands", "state-machine", "concepts"],
        "commands": ["init", "create", "list", "get", "update", "delete", "claim", "release", "transition", "attach", "depend", "link", "unlink", "links", "assign", "add-tag", "remove-tag", "children", "update-context", "mark-criterion", "comment", "comments", "history", "create-project", "list-projects", "set-project", "serve-mcp", "serve"],
        "usage": "aibuddy --ai-help <section|command>"
    });
    println!("{}", serde_json::to_string_pretty(&toc).unwrap());
}

fn print_ai_section(section: &str) {
    let output = match section {
        "commands" => ai_help_commands(),
        "state-machine" => ai_help_state_machine(),
        "concepts" => ai_help_concepts(),
        "init" => ai_help_init(),
        "create" => ai_help_create(),
        "list" => ai_help_list(),
        "get" => ai_help_get(),
        "update" => ai_help_update(),
        "delete" => ai_help_delete(),
        "claim" => ai_help_claim(),
        "release" => ai_help_release(),
        "transition" => ai_help_transition(),
        "attach" => ai_help_attach(),
        "depend" => ai_help_depend(),
        "link" => ai_help_link(),
        "unlink" => ai_help_unlink(),
        "links" => ai_help_links(),
        "assign" => ai_help_assign(),
        "add-tag" => ai_help_add_tag(),
        "remove-tag" => ai_help_remove_tag(),
        "children" => ai_help_children(),
        "update-context" => ai_help_update_context(),
        "mark-criterion" => ai_help_mark_criterion(),
        "comment" => ai_help_comment(),
        "comments" => ai_help_comments(),
        "history" => ai_help_history(),
        "serve-mcp" => ai_help_serve_mcp(),
        "serve" => ai_help_serve(),
        "create-project" => ai_help_create_project(),
        "list-projects" => ai_help_list_projects(),
        "set-project" => ai_help_set_project(),
        _ => {
            json!({
                "error": format!("Unknown section: {section}"),
                "available": ["commands", "state-machine", "concepts", "init", "create", "list", "get", "update", "delete", "claim", "release", "transition", "attach", "depend", "link", "unlink", "links", "assign", "add-tag", "remove-tag", "children", "update-context", "mark-criterion", "comment", "comments", "history", "create-project", "list-projects", "set-project", "serve-mcp", "serve"]
            })
        }
    };
    println!("{}", serde_json::to_string_pretty(&output).unwrap());
}

fn ai_help_commands() -> serde_json::Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "section": "commands",
        "commands": {
            "init": "Initialize agent identity (generates keypair, stores in local DB)",
            "create": "Create a new ticket",
            "list": "List tickets with optional filters",
            "get": "Get a ticket by ID",
            "update": "Update a ticket's fields (title, description, priority, type)",
            "delete": "Delete a ticket (must have no children)",
            "claim": "Claim a ticket for an agent",
            "release": "Release a claimed ticket back to open",
            "transition": "Transition a ticket to a new state",
            "attach": "Attach an artifact to a ticket",
            "depend": "Add a dependency between tickets",
            "link": "Add a typed link between tickets (blocks, relates_to, duplicates)",
            "unlink": "Remove a link between tickets",
            "links": "Show all links for a ticket",
            "assign": "Assign a ticket to an agent (separate from claiming)",
            "add-tag": "Add a tag to a ticket",
            "remove-tag": "Remove a tag from a ticket",
            "children": "List child tickets (direct or full subtree)",
            "update-context": "Update ticket context (append-only structured data)",
            "mark-criterion": "Mark an acceptance criterion as passed or failed",
            "comment": "Add a comment to a ticket",
            "comments": "List comments on a ticket",
            "history": "Show history events for a ticket",
            "create-project": "Create a new project",
            "list-projects": "List all projects",
            "set-project": "Set or clear the project for a ticket",
            "serve-mcp": "Start MCP server over stdio",
            "serve": "Start web dashboard server (HTTP + SSE)"
        },
        "global_args": {
            "--db <path>": "SQLite database path (default: aibuddy.db, env: AIBUDDY_DB)",
            "--profile <name>": "Use a specific agent profile (env: AIBUDDY_PROFILE)"
        },
        "usage": "aibuddy --ai-help <command> for detailed args"
    })
}

fn ai_help_state_machine() -> serde_json::Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "section": "state-machine",
        "states": ["open", "claimed", "in_progress", "review", "verified", "blocked", "done", "failed"],
        "transitions": {
            "open": ["claimed", "blocked"],
            "claimed": ["in_progress", "blocked"],
            "in_progress": ["review", "blocked"],
            "review": ["done", "verified", "claimed", "failed", "blocked"],
            "verified": ["done", "blocked"],
            "blocked": ["claimed"],
            "done": ["open"],
            "failed": ["open"]
        },
        "notes": [
            "done and failed can be reopened (transition to open), which sets the 'reopened' flag on the ticket",
            "Transitioning to failed requires a reason (--reason is mandatory)",
            "review → done: only allowed if requires_validation is false; otherwise returns validation_required error",
            "review → verified: allowed when requires_validation is true; sets verified_by to the agent",
            "review → claimed: rejection flow; requires a reason (--reason is mandatory)",
            "verified → done: completes the ticket after validation sign-off",
            "Any non-terminal state (including verified) can transition to blocked",
            "blocked returns to claimed",
            "Dependency check: transition to in_progress is blocked if unresolved dependencies exist",
            "Ownership is tracked in history but NOT enforced — any agent can modify any ticket"
        ]
    })
}

fn ai_help_concepts() -> serde_json::Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "section": "concepts",
        "ownership": {
            "description": "Tickets track who created and claimed them. Ownership is recorded in history but not enforced — any agent can modify any ticket.",
            "fields": ["creator", "claimed_by"]
        },
        "dependencies": {
            "description": "Tickets can depend on other tickets. A ticket cannot transition to in_progress if it has unresolved (non-done) dependencies.",
            "command": "aibuddy depend <id> --depends-on <other-id>"
        },
        "artifacts": {
            "description": "Files, logs, patches, or URIs attached to tickets. Stored as kind+content pairs.",
            "kinds": ["patch", "log", "output", "uri"]
        },
        "reopening": {
            "description": "Done and failed tickets can be reopened (transition to open). This sets the 'reopened' flag. Failure transitions require a reason.",
            "reopened_flag": "Boolean field on ticket, set to true when reopened from done/failed"
        },
        "history": {
            "description": "Append-only log of all mutations. Every state change, claim, release, and artifact attachment is recorded with timestamp and agent."
        },
        "output": {
            "description": "All CLI output is JSON. Errors are structured JSON to stderr."
        }
    })
}

fn ai_help_init() -> serde_json::Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "command": "init",
        "description": "Initialize agent identity. Generates an ed25519 keypair and stores it in the local identity database at ~/.config/aibuddy/aibuddy-local.db. Must be run before any other commands.",
        "usage": "aibuddy init --name <agent-name>",
        "args": {
            "--name": {"type": "string", "required": true, "description": "Agent name (human-readable identifier)"}
        },
        "output": "JSON with status, agent_name, public_key, db_path",
        "notes": [
            "Run this once per agent before using any other commands",
            "The generated keypair persists across sessions",
            "Public key is the agent's cryptographic identity"
        ]
    })
}

fn ai_help_create() -> serde_json::Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "command": "create",
        "description": "Create a new ticket",
        "usage": "aibuddy create --title <title> --creator <agent> [options]",
        "args": {
            "--title": {"type": "string", "required": true, "description": "Ticket title"},
            "--description": {"type": "string", "required": false, "description": "Ticket description"},
            "--ticket-type": {"type": "string", "required": false, "default": "task", "description": "Ticket type label"},
            "--priority": {"type": "enum", "required": false, "values": ["low", "medium", "high", "critical"], "default": "medium", "description": "Ticket priority"},
            "--creator": {"type": "string", "required": false, "description": "Agent ID of the creator (optional if identity configured via init)"},
            "--assignee": {"type": "string", "required": false, "description": "Assign to an agent (separate from claimed_by)"},
            "--parent": {"type": "integer", "required": false, "description": "Parent ticket ID (creates subtask)"},
            "--project": {"type": "string", "required": false, "description": "Project ID or name to assign ticket to"},
            "--requires-validation": {"type": "boolean", "required": false, "description": "Require human validation before marking done (must go through verified state)"}
        },
        "output": "Full ticket JSON object",
        "initial_state": "open"
    })
}

fn ai_help_list() -> serde_json::Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "command": "list",
        "description": "List tickets with optional filters",
        "usage": "aibuddy list [options]",
        "args": {
            "--state": {"type": "enum", "required": false, "values": ["open", "claimed", "in_progress", "review", "blocked", "done", "failed"], "description": "Filter by state"},
            "--priority": {"type": "enum", "required": false, "values": ["low", "medium", "high", "critical"], "description": "Filter by priority"},
            "--claimed-by": {"type": "string", "required": false, "description": "Filter by claiming agent"},
            "--creator": {"type": "string", "required": false, "description": "Filter by creator"},
            "--assignee": {"type": "string", "required": false, "description": "Filter by assignee"},
            "--tag": {"type": "string", "required": false, "description": "Filter by tag"},
            "--project": {"type": "string", "required": false, "description": "Filter by project (ID or name)"},
            "--brief": {"type": "boolean", "required": false, "description": "Compact output (id, title, state, priority, claimed_by, parent_id, depends_on)"}
        },
        "output": "Array of ticket JSON objects (full or brief)"
    })
}

fn ai_help_get() -> serde_json::Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "command": "get",
        "description": "Get a ticket by ID",
        "usage": "aibuddy get <id> [--brief]",
        "args": {
            "<id>": {"type": "integer", "required": true, "description": "Ticket ID"},
            "--brief": {"type": "boolean", "required": false, "description": "Compact output (id, title, state, priority, claimed_by, parent_id, depends_on)"}
        },
        "output": "Full or brief ticket JSON object"
    })
}

fn ai_help_claim() -> serde_json::Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "command": "claim",
        "description": "Claim a ticket for an agent. Transitions ticket from open to claimed.",
        "usage": "aibuddy claim <id> --agent <agent>",
        "args": {
            "<id>": {"type": "integer", "required": true, "description": "Ticket ID"},
            "--agent": {"type": "string", "required": true, "description": "Agent ID claiming the ticket"}
        },
        "output": "Updated ticket JSON object",
        "state_change": "open → claimed"
    })
}

fn ai_help_release() -> serde_json::Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "command": "release",
        "description": "Release a claimed ticket back to open.",
        "usage": "aibuddy release <id> --agent <agent>",
        "args": {
            "<id>": {"type": "integer", "required": true, "description": "Ticket ID"},
            "--agent": {"type": "string", "required": true, "description": "Agent ID releasing the ticket"}
        },
        "output": "Updated ticket JSON object",
        "state_change": "claimed → open"
    })
}

fn ai_help_transition() -> serde_json::Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "command": "transition",
        "description": "Transition a ticket to a new state. Validates the transition against the state machine.",
        "usage": "aibuddy transition <id> --to <state> --agent <agent> [--reason <reason>]",
        "args": {
            "<id>": {"type": "integer", "required": true, "description": "Ticket ID"},
            "--to": {"type": "enum", "required": true, "values": ["open", "claimed", "in_progress", "review", "verified", "blocked", "done", "failed"], "description": "Target state"},
            "--agent": {"type": "string", "required": true, "description": "Agent performing the transition"},
            "--reason": {"type": "string", "required": false, "description": "Reason for the transition (REQUIRED for failed and rejection)"}
        },
        "output": "Updated ticket JSON object",
        "notes": [
            "Transition must be valid per state machine (use --ai-help state-machine)",
            "Transition to in_progress blocked if ticket has unresolved dependencies",
            "--reason is REQUIRED when transitioning to failed (failure metadata)",
            "--reason is REQUIRED when transitioning review → claimed (rejection)",
            "review → done is blocked if ticket has requires_validation=true (must go through verified first)",
            "review → verified sets verified_by to the agent",
            "Transitioning done/failed → open sets the 'reopened' flag on the ticket",
            "Ownership is not enforced — any agent can transition any ticket"
        ]
    })
}

fn ai_help_attach() -> serde_json::Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "command": "attach",
        "description": "Attach an artifact to a ticket",
        "usage": "aibuddy attach <id> --kind <kind> --content <content> --agent <agent>",
        "args": {
            "<id>": {"type": "integer", "required": true, "description": "Ticket ID"},
            "--kind": {"type": "string", "required": true, "description": "Artifact kind (e.g. patch, log, output, uri)"},
            "--content": {"type": "string", "required": true, "description": "Artifact content"},
            "--agent": {"type": "string", "required": true, "description": "Agent attaching the artifact"}
        },
        "output": "JSON with artifact_id and ticket_id"
    })
}

fn ai_help_depend() -> serde_json::Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "command": "depend",
        "description": "Add a dependency between tickets. The first ticket depends on the second.",
        "usage": "aibuddy depend <id> --depends-on <other-id>",
        "args": {
            "<id>": {"type": "integer", "required": true, "description": "Ticket that has the dependency"},
            "--depends-on": {"type": "integer", "required": true, "description": "Ticket that must be completed first"}
        },
        "output": "JSON with ticket_id and depends_on",
        "notes": ["Self-dependencies are rejected", "Blocks transition to in_progress until dependency is done"]
    })
}

fn ai_help_history() -> serde_json::Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "command": "history",
        "description": "Show history events for a ticket. Append-only log of all mutations.",
        "usage": "aibuddy history <id>",
        "args": {
            "<id>": {"type": "integer", "required": true, "description": "Ticket ID"}
        },
        "output": "Array of history event objects (event_type, agent_id, from_state, to_state, reason, timestamp)"
    })
}

fn ai_help_update() -> serde_json::Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "command": "update",
        "description": "Update a ticket's fields (title, description, priority, type)",
        "usage": "aibuddy update <id> [options]",
        "args": {
            "<id>": {"type": "integer", "required": true, "description": "Ticket ID"},
            "--title": {"type": "string", "required": false, "description": "New title"},
            "--description": {"type": "string", "required": false, "description": "New description"},
            "--priority": {"type": "enum", "required": false, "values": ["low", "medium", "high", "critical"], "description": "New priority"},
            "--ticket-type": {"type": "string", "required": false, "description": "New ticket type label"},
            "--agent": {"type": "string", "required": false, "description": "Agent ID (optional if identity configured via init)"}
        },
        "output": "Updated ticket JSON object"
    })
}

fn ai_help_delete() -> serde_json::Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "command": "delete",
        "description": "Delete a ticket. Fails if ticket has children.",
        "usage": "aibuddy delete <id> [--agent <agent>]",
        "args": {
            "<id>": {"type": "integer", "required": true, "description": "Ticket ID"},
            "--agent": {"type": "string", "required": false, "description": "Agent ID (optional if identity configured via init)"}
        },
        "output": "JSON with deleted ticket ID"
    })
}

fn ai_help_link() -> serde_json::Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "command": "link",
        "description": "Add a typed link between tickets",
        "usage": "aibuddy link <id> --target <id> --link-type <type> [--agent <agent>]",
        "args": {
            "<id>": {"type": "integer", "required": true, "description": "Source ticket ID"},
            "--target": {"type": "integer", "required": true, "description": "Target ticket ID"},
            "--link-type": {"type": "string", "required": true, "description": "Link type: blocks, relates_to, duplicates"},
            "--agent": {"type": "string", "required": false, "description": "Agent ID (optional if identity configured via init)"}
        },
        "output": "Array of all links for the source ticket"
    })
}

fn ai_help_unlink() -> serde_json::Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "command": "unlink",
        "description": "Remove a link between tickets",
        "usage": "aibuddy unlink <id> --target <id> --link-type <type> [--agent <agent>]",
        "args": {
            "<id>": {"type": "integer", "required": true, "description": "Source ticket ID"},
            "--target": {"type": "integer", "required": true, "description": "Target ticket ID"},
            "--link-type": {"type": "string", "required": true, "description": "Link type to remove"},
            "--agent": {"type": "string", "required": false, "description": "Agent ID (optional if identity configured via init)"}
        },
        "output": "Array of remaining links for the source ticket"
    })
}

fn ai_help_links() -> serde_json::Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "command": "links",
        "description": "Show all links for a ticket",
        "usage": "aibuddy links <id>",
        "args": {
            "<id>": {"type": "integer", "required": true, "description": "Ticket ID"}
        },
        "output": "Array of link objects (source_id, target_id, link_type)"
    })
}

fn ai_help_assign() -> serde_json::Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "command": "assign",
        "description": "Assign a ticket to an agent (separate from claiming). Omit --to to unassign.",
        "usage": "aibuddy assign <id> [--to <agent>] [--agent <agent>]",
        "args": {
            "<id>": {"type": "integer", "required": true, "description": "Ticket ID"},
            "--to": {"type": "string", "required": false, "description": "Agent to assign to (omit to unassign)"},
            "--agent": {"type": "string", "required": false, "description": "Agent ID performing the assignment (optional if identity configured via init)"}
        },
        "output": "Updated ticket JSON object"
    })
}

fn ai_help_add_tag() -> serde_json::Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "command": "add-tag",
        "description": "Add a tag to a ticket",
        "usage": "aibuddy add-tag <id> --tag <tag> [--agent <agent>]",
        "args": {
            "<id>": {"type": "integer", "required": true, "description": "Ticket ID"},
            "--tag": {"type": "string", "required": true, "description": "Tag to add"},
            "--agent": {"type": "string", "required": false, "description": "Agent ID (optional if identity configured via init)"}
        },
        "output": "Updated ticket JSON object (includes tags array)"
    })
}

fn ai_help_remove_tag() -> serde_json::Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "command": "remove-tag",
        "description": "Remove a tag from a ticket",
        "usage": "aibuddy remove-tag <id> --tag <tag> [--agent <agent>]",
        "args": {
            "<id>": {"type": "integer", "required": true, "description": "Ticket ID"},
            "--tag": {"type": "string", "required": true, "description": "Tag to remove"},
            "--agent": {"type": "string", "required": false, "description": "Agent ID (optional if identity configured via init)"}
        },
        "output": "Updated ticket JSON object (includes tags array)"
    })
}

fn ai_help_children() -> serde_json::Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "command": "children",
        "description": "List child tickets of a parent (direct children or full subtree)",
        "usage": "aibuddy children <id> [--recursive] [--brief]",
        "args": {
            "<id>": {"type": "integer", "required": true, "description": "Parent ticket ID"},
            "--recursive": {"type": "boolean", "required": false, "description": "Include full subtree recursively"},
            "--brief": {"type": "boolean", "required": false, "description": "Compact output"}
        },
        "output": "Array of ticket objects (brief or full)"
    })
}

fn ai_help_update_context() -> serde_json::Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "command": "update-context",
        "description": "Update ticket context (append-only structured data). Arrays extend, environment is set-once, custom keys merge.",
        "usage": "aibuddy update-context <id> --context <json> [--agent <agent>]",
        "args": {
            "<id>": {"type": "integer", "required": true, "description": "Ticket ID"},
            "--context": {"type": "string", "required": true, "description": "Context JSON (TicketContext structure with code_refs, environment, acceptance_criteria, prior_attempts, input_artifacts, custom)"},
            "--agent": {"type": "string", "required": false, "description": "Agent ID (optional if identity configured via init)"}
        },
        "output": "Updated ticket JSON object (includes context)"
    })
}

fn ai_help_mark_criterion() -> serde_json::Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "command": "mark-criterion",
        "description": "Mark an acceptance criterion as passed or failed. Updates the criterion's 'met' field in the ticket context.",
        "usage": "aibuddy mark-criterion <id> --index <n> --met <bool> [--agent <agent>]",
        "args": {
            "<id>": {"type": "integer", "required": true, "description": "Ticket ID"},
            "--index": {"type": "integer", "required": true, "description": "Zero-based index of the acceptance criterion"},
            "--met": {"type": "boolean", "required": true, "description": "Whether the criterion is met (true = pass, false = fail)"},
            "--agent": {"type": "string", "required": false, "description": "Agent ID (optional if identity configured via init)"}
        },
        "output": "Updated ticket JSON object (includes context with updated criterion)",
        "notes": [
            "Acceptance criteria must be set in ticket context first (via update-context)",
            "Index is zero-based — first criterion is index 0",
            "Each criterion tracks: criterion (text), checkable (bool), check_command (optional), met (optional bool)"
        ]
    })
}

fn ai_help_comment() -> serde_json::Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "command": "comment",
        "description": "Add a comment to a ticket (agent-to-agent notes, separate from history)",
        "usage": "aibuddy comment <id> --content <text> [--agent <agent>]",
        "args": {
            "<id>": {"type": "integer", "required": true, "description": "Ticket ID"},
            "--content": {"type": "string", "required": true, "description": "Comment content"},
            "--agent": {"type": "string", "required": false, "description": "Agent ID (optional if identity configured via init)"}
        },
        "output": "Comment object (id, ticket_id, agent_id, content, created_at)"
    })
}

fn ai_help_comments() -> serde_json::Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "command": "comments",
        "description": "List all comments on a ticket",
        "usage": "aibuddy comments <id>",
        "args": {
            "<id>": {"type": "integer", "required": true, "description": "Ticket ID"}
        },
        "output": "Array of comment objects"
    })
}

fn ai_help_serve_mcp() -> serde_json::Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "command": "serve-mcp",
        "description": "Start MCP server over stdio. Exposes all ticket operations as MCP tools.",
        "usage": "aibuddy serve-mcp",
        "tools": ["create_ticket", "get_ticket", "list_tickets", "claim_ticket", "release_ticket", "transition_ticket", "attach_artifact", "add_dependency", "get_history"],
        "transport": "stdio (JSON-RPC over stdin/stdout)"
    })
}

fn ai_help_serve() -> serde_json::Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "command": "serve",
        "description": "Start web dashboard server. Serves HTML UI + JSON API + SSE live events.",
        "usage": "aibuddy serve [--port <port>]",
        "args": {
            "--port": {"type": "integer", "required": false, "default": 3000, "description": "Port to listen on"}
        },
        "endpoints": {
            "/": "Main page — ticket list with filters",
            "/tickets/:id": "Ticket detail page",
            "/api/tickets": "GET — list tickets (query params: state, priority, claimed_by, creator, assignee, tag, ticket_type)",
            "/api/tickets/:id": "GET — full ticket detail with comments, history, deps, children",
            "/api/tickets/:id/transition": "POST — transition ticket state (body: {to, agent?, reason?})",
            "/api/tickets/:id/criteria/:index": "POST — mark acceptance criterion (body: {met, agent?})",
            "/api/tickets/:id/comments": "GET/POST — list or add comments (body: {content, agent?})",
            "/api/events": "SSE — live event stream (ticket_updated, comment_added)"
        }
    })
}

fn ai_help_create_project() -> serde_json::Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "command": "create-project",
        "description": "Create a new project. Projects scope tickets for multi-project use.",
        "usage": "aibuddy create-project --name <name> [options]",
        "args": {
            "--name": {"type": "string", "required": true, "description": "Project name (must be unique)"},
            "--description": {"type": "string", "required": false, "description": "Project description"},
            "--parent": {"type": "integer", "required": false, "description": "Parent project ID (for hierarchy)"}
        },
        "output": "Full project JSON object"
    })
}

fn ai_help_list_projects() -> serde_json::Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "command": "list-projects",
        "description": "List all projects",
        "usage": "aibuddy list-projects",
        "args": {},
        "output": "Array of project JSON objects"
    })
}

fn ai_help_set_project() -> serde_json::Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "command": "set-project",
        "description": "Set or clear the project for a ticket",
        "usage": "aibuddy set-project <id> [--project <project>] [--agent <agent>]",
        "args": {
            "<id>": {"type": "integer", "required": true, "description": "Ticket ID"},
            "--project": {"type": "string", "required": false, "description": "Project ID or name (omit to clear project)"},
            "--agent": {"type": "string", "required": false, "description": "Agent ID (optional if identity configured)"}
        },
        "output": "Updated ticket JSON object"
    })
}

/// Print the traditional human-formatted help
pub fn print_human_help() {
    println!("aibuddy — Machine-Native Ticket System for AI Agents");
    println!();
    println!("A lightweight, machine-first work coordination system for AI agents.");
    println!("Strict state machine, dependency tracking, append-only history.");
    println!();
    println!("USAGE:");
    println!("    aibuddy [OPTIONS] <COMMAND>");
    println!();
    println!("OPTIONS:");
    println!("    --db <PATH>       Path to SQLite database (default: aibuddy.db, env: AIBUDDY_DB)");
    println!("    --help            Show this help overview");
    println!("    --human-help      Show this formatted documentation");
    println!("    --ai-help [SEC]   Show structured JSON reference for AI agents");
    println!();
    println!("COMMANDS:");
    println!("    init              Initialize agent identity (run once per agent)");
    println!("        --name <NAME>             Agent name (required)");
    println!();
    println!("    create            Create a new ticket");
    println!("        --title <TITLE>           Ticket title (required)");
    println!("        --description <DESC>      Ticket description");
    println!("        --ticket-type <TYPE>       Ticket type label (default: task)");
    println!("        --priority <PRIORITY>     low | medium | high | critical (default: medium)");
    println!("        --creator <AGENT>         Creator agent ID (required)");
    println!("        --requires-validation     Require human validation before done");
    println!();
    println!("    list              List tickets with optional filters");
    println!("        --state <STATE>           Filter by state");
    println!("        --priority <PRIORITY>     Filter by priority");
    println!("        --claimed-by <AGENT>      Filter by claiming agent");
    println!("        --creator <AGENT>         Filter by creator");
    println!();
    println!("    get <ID>          Get a ticket by ID");
    println!();
    println!("    claim <ID>        Claim a ticket for an agent");
    println!("        --agent <AGENT>           Agent ID (required)");
    println!();
    println!("    release <ID>      Release a claimed ticket back to open");
    println!("        --agent <AGENT>           Agent ID (required)");
    println!();
    println!("    transition <ID>   Transition a ticket to a new state");
    println!("        --to <STATE>              Target state (required)");
    println!("        --agent <AGENT>           Agent ID (required)");
    println!("        --reason <REASON>         Reason for transition");
    println!();
    println!("    attach <ID>       Attach an artifact to a ticket");
    println!("        --kind <KIND>             Artifact kind: patch, log, output, uri (required)");
    println!("        --content <CONTENT>       Artifact content (required)");
    println!("        --agent <AGENT>           Agent ID (required)");
    println!();
    println!("    depend <ID>       Add a dependency between tickets");
    println!("        --depends-on <OTHER-ID>   Ticket that must be completed first (required)");
    println!();
    println!("    history <ID>      Show history events for a ticket");
    println!();
    println!("    create-project    Create a new project");
    println!("        --name <NAME>              Project name (required, must be unique)");
    println!("        --description <DESC>       Project description");
    println!("        --parent <ID>              Parent project ID (for hierarchy)");
    println!();
    println!("    list-projects     List all projects");
    println!();
    println!("    set-project <ID>  Set or clear the project for a ticket");
    println!("        --project <PROJECT>        Project ID or name (omit to clear)");
    println!("        --agent <AGENT>            Agent ID");
    println!();
    println!("    serve-mcp         Start MCP server over stdio");
    println!();
    println!("    mark-criterion <ID>  Mark an acceptance criterion as passed/failed");
    println!("        --index <N>               Zero-based criterion index (required)");
    println!("        --met <BOOL>              true for pass, false for fail (required)");
    println!("        --agent <AGENT>           Agent ID");
    println!();
    println!("STATE MACHINE:");
    println!("    open → claimed → in_progress → review → done | failed");
    println!("    review → verified → done   (when requires_validation is true)");
    println!("    review → claimed           (rejection, reason required)");
    println!("    done/failed → open (reopened flag set)");
    println!("    Any non-terminal state (incl. verified) → blocked");
    println!("    blocked → claimed");
    println!();
    println!("NOTES:");
    println!("    --reason is REQUIRED when transitioning to failed");
    println!("    --reason is REQUIRED when rejecting (review → claimed)");
    println!("    --requires-validation on create gates review → done (must go through verified)");
    println!("    Ownership is tracked but NOT enforced (any agent can modify any ticket)");
    println!();
    println!("All output is JSON. Errors are structured JSON to stderr.");
}
