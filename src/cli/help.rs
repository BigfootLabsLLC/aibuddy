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
    println!("Commands: init, create, list, get, claim, release, transition, attach, depend, history, serve-mcp");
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
        "commands": ["init", "create", "list", "get", "claim", "release", "transition", "attach", "depend", "history", "serve-mcp"],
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
        "claim" => ai_help_claim(),
        "release" => ai_help_release(),
        "transition" => ai_help_transition(),
        "attach" => ai_help_attach(),
        "depend" => ai_help_depend(),
        "history" => ai_help_history(),
        "serve-mcp" => ai_help_serve_mcp(),
        _ => {
            json!({
                "error": format!("Unknown section: {section}"),
                "available": ["commands", "state-machine", "concepts", "init", "create", "list", "get", "claim", "release", "transition", "attach", "depend", "history", "serve-mcp"]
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
            "claim": "Claim a ticket for an agent",
            "release": "Release a claimed ticket back to open",
            "transition": "Transition a ticket to a new state",
            "attach": "Attach an artifact to a ticket",
            "depend": "Add a dependency between tickets",
            "history": "Show history events for a ticket",
            "serve-mcp": "Start MCP server over stdio"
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
        "states": ["open", "claimed", "in_progress", "review", "blocked", "done", "failed"],
        "transitions": {
            "open": ["claimed", "blocked"],
            "claimed": ["in_progress", "blocked"],
            "in_progress": ["review", "blocked"],
            "review": ["done", "failed", "blocked"],
            "blocked": ["claimed"],
            "done": ["open"],
            "failed": ["open"]
        },
        "notes": [
            "done and failed can be reopened (transition to open), which sets the 'reopened' flag on the ticket",
            "Transitioning to failed requires a reason (--reason is mandatory)",
            "Any non-terminal state can transition to blocked",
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
            "--type": {"type": "string", "required": false, "default": "task", "description": "Ticket type label"},
            "--priority": {"type": "enum", "required": false, "values": ["low", "medium", "high", "critical"], "default": "medium", "description": "Ticket priority"},
            "--creator": {"type": "string", "required": true, "description": "Agent ID of the creator"}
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
            "--creator": {"type": "string", "required": false, "description": "Filter by creator"}
        },
        "output": "Array of ticket JSON objects"
    })
}

fn ai_help_get() -> serde_json::Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "command": "get",
        "description": "Get a ticket by ID",
        "usage": "aibuddy get <id>",
        "args": {
            "<id>": {"type": "integer", "required": true, "description": "Ticket ID"}
        },
        "output": "Full ticket JSON object"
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
            "--to": {"type": "enum", "required": true, "values": ["open", "claimed", "in_progress", "review", "blocked", "done", "failed"], "description": "Target state"},
            "--agent": {"type": "string", "required": true, "description": "Agent performing the transition"},
            "--reason": {"type": "string", "required": false, "description": "Reason for the transition (REQUIRED when --to is 'failed')"}
        },
        "output": "Updated ticket JSON object",
        "notes": [
            "Transition must be valid per state machine (use --ai-help state-machine)",
            "Transition to in_progress blocked if ticket has unresolved dependencies",
            "--reason is REQUIRED when transitioning to failed (failure metadata)",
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
    println!("        --type <TYPE>             Ticket type label (default: task)");
    println!("        --priority <PRIORITY>     low | medium | high | critical (default: medium)");
    println!("        --creator <AGENT>         Creator agent ID (required)");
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
    println!("    serve-mcp         Start MCP server over stdio");
    println!();
    println!("STATE MACHINE:");
    println!("    open → claimed → in_progress → review → done | failed");
    println!("    done/failed → open (reopened flag set)");
    println!("    Any non-terminal state → blocked");
    println!("    blocked → claimed");
    println!();
    println!("NOTES:");
    println!("    --reason is REQUIRED when transitioning to failed");
    println!("    Ownership is tracked but NOT enforced (any agent can modify any ticket)");
    println!();
    println!("All output is JSON. Errors are structured JSON to stderr.");
}
