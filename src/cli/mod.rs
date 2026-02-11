pub mod commands;
pub mod help;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "aibuddy",
    about = "Machine-native ticket system for AI agent coordination",
    disable_help_flag = true,
    disable_help_subcommand = true
)]
pub struct Cli {
    /// Path to SQLite database (or set AIBUDDY_DB env var)
    #[arg(long, global = true)]
    pub db: Option<String>,

    /// Show help overview
    #[arg(long, global = true)]
    pub help: bool,

    /// Show formatted documentation for humans
    #[arg(long, global = true)]
    pub human_help: bool,

    /// Show structured JSON reference for AI agents. Pass a section or command name for detail.
    #[arg(long, global = true, num_args = 0..=1, default_missing_value = "")]
    pub ai_help: Option<String>,

    /// Use a specific agent profile (or set AIBUDDY_PROFILE env var)
    #[arg(long, global = true)]
    pub profile: Option<String>,

    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommand)]
pub enum Command {
    /// Create a new ticket
    Create {
        /// Ticket title
        #[arg(long)]
        title: String,
        /// Ticket description
        #[arg(long)]
        description: Option<String>,
        /// Ticket type (default: task)
        #[arg(long, name = "type")]
        ticket_type: Option<String>,
        /// Priority: low, medium, high, critical
        #[arg(long)]
        priority: Option<String>,
        /// Creator agent ID (optional if identity configured via `init`)
        #[arg(long)]
        creator: Option<String>,
        /// Assigned agent (intended worker, separate from claimed_by)
        #[arg(long)]
        assignee: Option<String>,
        /// Parent ticket ID (creates subtask)
        #[arg(long)]
        parent: Option<i64>,
        /// Project ID or name to assign the ticket to
        #[arg(long)]
        project: Option<String>,
        /// Require human validation before done (must go through verified state)
        #[arg(long)]
        requires_validation: bool,
    },
    /// List tickets with optional filters
    List {
        /// Filter by state
        #[arg(long)]
        state: Option<String>,
        /// Filter by priority
        #[arg(long)]
        priority: Option<String>,
        /// Filter by claimed agent
        #[arg(long)]
        claimed_by: Option<String>,
        /// Filter by creator
        #[arg(long)]
        creator: Option<String>,
        /// Filter by assignee
        #[arg(long)]
        assignee: Option<String>,
        /// Filter by tag
        #[arg(long)]
        tag: Option<String>,
        /// Filter by project (ID or name)
        #[arg(long)]
        project: Option<String>,
        /// Compact output (id, title, state, priority, claimed_by only)
        #[arg(long)]
        brief: bool,
    },
    /// Update a ticket's fields (title, description, priority, type)
    Update {
        /// Ticket ID
        id: i64,
        /// New title
        #[arg(long)]
        title: Option<String>,
        /// New description
        #[arg(long)]
        description: Option<String>,
        /// New priority
        #[arg(long)]
        priority: Option<String>,
        /// New ticket type
        #[arg(long, name = "type")]
        ticket_type: Option<String>,
        /// Agent ID (optional if identity configured via `init`)
        #[arg(long)]
        agent: Option<String>,
    },
    /// Delete a ticket
    Delete {
        /// Ticket ID
        id: i64,
        /// Agent ID (optional if identity configured via `init`)
        #[arg(long)]
        agent: Option<String>,
    },
    /// Get a ticket by ID
    Get {
        /// Ticket ID
        id: i64,
        /// Compact output (id, title, state, priority, claimed_by only)
        #[arg(long)]
        brief: bool,
    },
    /// Claim a ticket
    Claim {
        /// Ticket ID
        id: i64,
        /// Agent ID (optional if identity configured via `init`)
        #[arg(long)]
        agent: Option<String>,
    },
    /// Release a claimed ticket back to open
    Release {
        /// Ticket ID
        id: i64,
        /// Agent ID (optional if identity configured via `init`)
        #[arg(long)]
        agent: Option<String>,
    },
    /// Transition a ticket to a new state
    Transition {
        /// Ticket ID
        id: i64,
        /// Target state
        #[arg(long)]
        to: String,
        /// Agent ID (optional if identity configured via `init`)
        #[arg(long)]
        agent: Option<String>,
        /// Reason for transition
        #[arg(long)]
        reason: Option<String>,
    },
    /// Attach an artifact to a ticket
    Attach {
        /// Ticket ID
        id: i64,
        /// Artifact kind (patch, log, output, uri)
        #[arg(long)]
        kind: String,
        /// Artifact content
        #[arg(long)]
        content: String,
        /// Agent ID (optional if identity configured via `init`)
        #[arg(long)]
        agent: Option<String>,
    },
    /// Add a typed link between tickets (blocks, relates_to, duplicates)
    Link {
        /// Source ticket ID
        id: i64,
        /// Target ticket ID
        #[arg(long)]
        target: i64,
        /// Link type: blocks, relates_to, duplicates
        #[arg(long, name = "type")]
        link_type: String,
        /// Agent ID (optional if identity configured via `init`)
        #[arg(long)]
        agent: Option<String>,
    },
    /// Remove a link between tickets
    Unlink {
        /// Source ticket ID
        id: i64,
        /// Target ticket ID
        #[arg(long)]
        target: i64,
        /// Link type to remove
        #[arg(long, name = "type")]
        link_type: String,
        /// Agent ID (optional if identity configured via `init`)
        #[arg(long)]
        agent: Option<String>,
    },
    /// Show all links for a ticket
    Links {
        /// Ticket ID
        id: i64,
    },
    /// Add a dependency between tickets
    Depend {
        /// Ticket ID that has the dependency
        id: i64,
        /// Ticket ID that must be completed first
        #[arg(long)]
        depends_on: i64,
    },
    /// Assign a ticket to an agent (separate from claiming)
    Assign {
        /// Ticket ID
        id: i64,
        /// Agent to assign to (omit to unassign)
        #[arg(long)]
        to: Option<String>,
        /// Agent ID performing the assignment (optional if identity configured via `init`)
        #[arg(long)]
        agent: Option<String>,
    },
    /// Add a tag to a ticket
    AddTag {
        /// Ticket ID
        id: i64,
        /// Tag to add
        #[arg(long)]
        tag: String,
        /// Agent ID (optional if identity configured via `init`)
        #[arg(long)]
        agent: Option<String>,
    },
    /// Remove a tag from a ticket
    RemoveTag {
        /// Ticket ID
        id: i64,
        /// Tag to remove
        #[arg(long)]
        tag: String,
        /// Agent ID (optional if identity configured via `init`)
        #[arg(long)]
        agent: Option<String>,
    },
    /// List child tickets (direct children or full subtree)
    Children {
        /// Parent ticket ID
        id: i64,
        /// Include full subtree recursively
        #[arg(long)]
        recursive: bool,
        /// Compact output
        #[arg(long)]
        brief: bool,
    },
    /// Update ticket context (append-only structured data)
    UpdateContext {
        /// Ticket ID
        id: i64,
        /// Context JSON (TicketContext structure)
        #[arg(long)]
        context: String,
        /// Agent ID (optional if identity configured via `init`)
        #[arg(long)]
        agent: Option<String>,
    },
    /// Add a comment to a ticket
    Comment {
        /// Ticket ID
        id: i64,
        /// Comment content
        #[arg(long)]
        content: String,
        /// Agent ID (optional if identity configured via `init`)
        #[arg(long)]
        agent: Option<String>,
    },
    /// List comments on a ticket
    Comments {
        /// Ticket ID
        id: i64,
    },
    /// Mark an acceptance criterion as passed or failed
    MarkCriterion {
        /// Ticket ID
        id: i64,
        /// Zero-based index of the criterion
        #[arg(long)]
        index: usize,
        /// Whether the criterion is met (true = pass, false = fail)
        #[arg(long)]
        met: String,
        /// Agent ID (optional if identity configured via `init`)
        #[arg(long)]
        agent: Option<String>,
    },
    /// Show history for a ticket
    History {
        /// Ticket ID
        id: i64,
    },
    /// Create a new project
    CreateProject {
        /// Project name (unique)
        #[arg(long)]
        name: String,
        /// Project description
        #[arg(long)]
        description: Option<String>,
        /// Parent project ID (for hierarchy)
        #[arg(long)]
        parent: Option<i64>,
    },
    /// List all projects
    ListProjects,
    /// Set or clear the project for a ticket
    SetProject {
        /// Ticket ID
        id: i64,
        /// Project ID or name (omit to clear)
        #[arg(long)]
        project: Option<String>,
        /// Agent ID (optional if identity configured via `init`)
        #[arg(long)]
        agent: Option<String>,
    },
    /// Start MCP server over stdio
    ServeMcp,
    /// Start web server for human dashboard
    Serve {
        /// Port to listen on
        #[arg(long, default_value = "3000")]
        port: u16,
    },
    /// Output a CLAUDE.md snippet with AI agent best practices for using aibuddy
    InitClaude,
    /// Initialize agent identity (generates keypair, stores in local DB)
    Init {
        /// Agent name
        #[arg(long)]
        name: String,
        /// Do not set this profile as the default
        #[arg(long)]
        no_default: bool,
    },
}
