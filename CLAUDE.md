# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Work Tracking — USE THE TICKET SYSTEM

**Always use aibuddy tickets to track your work.** The DB is at `~/.config/aibuddy/aibuddy.db`.

- Before starting work, run `aibuddy list --brief` to see what needs doing
- Claim and transition tickets to `in_progress` when you start a block of work
- Transition to `review` then `done` when complete
- When you discover new work requirements, create tickets and set dependencies
- Use `aibuddy children <parent-id> --brief` to check sprint progress
- The web dashboard at `./start-web.sh` shows live ticket status for humans

Example workflow:
```bash
export AIBUDDY_DB=~/.config/aibuddy/aibuddy.db
aibuddy list --brief                           # See what's open
aibuddy claim <id> --agent claude-opus         # Claim it
aibuddy transition <id> --to in_progress --agent claude-opus  # Start work
# ... do the work ...
aibuddy transition <id> --to review --agent claude-opus       # Done, ready for review
aibuddy transition <id> --to done --agent claude-opus         # Complete
```

## Project Overview

A machine-native ticket system for AI agent coordination. Not a project management UI — this is infrastructure that provides durable, structured work tracking with strict state machine enforcement, dependency tracking, and append-only history. Agents interact via CLI/API/MCP, not chat memory. See README.md for full roadmap.

## Architecture

```
aibuddy (single binary)
├── CLI layer (clap)           ─┐
├── MCP server (rmcp/stdio)     ├──→ TicketService<S: Storage>  ──→ SqliteStorage
├── HTTP API (axum) [planned]  ─┘
```

- **Core service layer** (`src/core/`): Shared business logic (state machine, validation) used by all interfaces. Synchronous — no async in core.
- **CLI interface** (`src/cli/`): Primary human/agent interaction surface via `clap` derive. All output is JSON.
- **MCP server** (`src/mcp/`): Machine-callable tool surface over stdio via `rmcp` 0.14. Uses `#[tool_router]` + `#[tool_handler]` macros, `Parameters<T>` wrapper.
- **Persistence** (`src/storage/`): `Storage` trait + `SqliteStorage` impl. rusqlite with bundled SQLite, WAL mode.

### Module Layout

```
src/
  main.rs              # Entry point, dispatches CLI vs MCP
  lib.rs               # Re-exports
  core/
    ticket.rs          # TicketState, Priority, Ticket, NewTicket, TicketFilter
    state_machine.rs   # can_transition() logic
    error.rs           # TicketError enum (thiserror)
    history.rs         # HistoryEvent, NewHistoryEvent
    service.rs         # TicketService — central business logic
  storage/
    mod.rs             # Storage trait
    sqlite.rs          # SqliteStorage implementation
    migrations.rs      # Schema SQL
  cli/
    mod.rs             # Clap structs + subcommands
    commands.rs        # Command handlers
  mcp/
    mod.rs             # MCP server startup
    handler.rs         # TicketMcpServer with #[tool] methods
```

### Ticket State Machine

Current:
```
open → claimed → in_progress → review → done | failed
any (except done/failed) → blocked
blocked → claimed
```

Target (Phase A + Phase D):
```
open → claimed → in_progress → review → [verified →] done
                                    └──→ failed
done → open (reopened flag set)
failed → open (reopened flag set, failure metadata required)
review → claimed (rejection with reason)
any (except done/failed) → blocked
blocked → claimed
```

### Key Invariants

- Ownership is tracked (via history) but **not enforced** — any agent can modify any ticket
- All writes are atomic and idempotent where practical
- History is append-only — every successful mutation is recorded
- Structured errors: `invalid_transition`, `dependency_blocked`
- Ticket types are labels for filtering/display — no behavioral differences between types

### Target Data Model (not all implemented yet)

- **Ticket types**: freeform string label (e.g. "task", "bug", "feature") — no behavioral differences (currently freeform string, correct)
- **Structured context**: typed fields replacing opaque JSON blobs — `code_refs`, `environment`, `acceptance_criteria`, `prior_attempts`, `input_artifacts`, `custom` (currently `inputs`/`constraints`/`acceptance` as raw JSON). Immutable to agents.
- **Reopened flag**: bool on ticket, set when reopened from done/failed
- **Failure metadata**: which step failed, who failed it, reason (required), suggested next steps
- **Parent/child**: `parent_id` on tickets for subtask hierarchy (not yet implemented)
- **Projects**: hierarchical project structure, tickets scoped to project (not yet implemented)
- **Assignee vs claimed_by**: assignee = intended agent, claimed_by = who picked it up (currently only claimed_by exists)
- **Labels/tags**: freeform tags for filtering, including review requirements like `review:human` (not yet implemented)
- **Typed cross-links**: `blocks`, `relates_to`, `duplicates` (currently only `depends_on`)
- **Comments**: agent-to-agent notes, separate from history (not yet implemented)
- **Agent identity**: local SQLite DB at `<config_dir>/aibuddy/aibuddy-local.db` with profiles + keypairs (not yet implemented)

### Planned CLI Ergonomics (Phase A)

- **Dual help**: `--help` → short banner, directs to `--human-help` (formatted) or `--ai-help` (progressive JSON TOC, then `--ai-help <section|command>` for detail). Includes `schema_version`.
- **Implicit identity**: Commands resolve agent from local identity DB instead of requiring `--agent` on every call.
- **`--brief` flag**: Compact output for `get`/`list` — just id, title, state, priority, claimed_by.

## Build & Development

```bash
cargo build            # Build (outputs to target/debug/aibuddy)
cargo test             # Run all tests (14 tests)
cargo build --release  # Release build
```

Binary name: `aibuddy`. Database defaults to `aibuddy.db` in cwd, override with `--db <path>` or `AIBUDDY_DB` env var.

### CLI Commands

```bash
aibuddy create --title "Fix bug" --creator agent-1 [--description "..."] [--priority high] [--type bug]
aibuddy list [--state open] [--priority high] [--creator agent-1] [--claimed-by agent-1]
aibuddy get <id>
aibuddy claim <id> --agent agent-1
aibuddy release <id> --agent agent-1
aibuddy transition <id> --to in_progress --agent agent-1 [--reason "starting work"]
aibuddy attach <id> --kind log --content "output" --agent agent-1
aibuddy depend <id> --depends-on <other-id>
aibuddy history <id>
aibuddy serve-mcp
```

### MCP Tools

`aibuddy serve-mcp` exposes 9 tools: `create_ticket`, `get_ticket`, `list_tickets`, `claim_ticket`, `release_ticket`, `transition_ticket`, `attach_artifact`, `add_dependency`, `get_history`.

### SQLite Schema

4 tables: `tickets`, `dependencies`, `history`, `artifacts`. Pragmas: WAL mode, foreign_keys=ON, busy_timeout=5000. Migrations: numbered embedded migrations (V1, V2, ...) in `migrations.rs`, applied sequentially on startup, version tracked in `schema_version` table.

## Development Guidelines

- Core logic stays synchronous — async only in MCP/HTTP interface layers
- All interfaces (CLI, MCP, HTTP) go through `TicketService` — never bypass the service layer
- All output is structured JSON — this is a machine-first tool
- CLI and MCP must maintain feature parity
- Storage changes require migration support (schema versioning)
- New features should include tests in the relevant module
- rmcp 0.14 patterns: see `src/mcp/handler.rs` for working examples of `#[tool_router]`, `#[tool_handler]`, `Parameters<T>`

## Roadmap Summary

See README.md for detailed descriptions. Phases are sequential — execute A1→A2→...→A6, then B1→B2→...→B6, etc.

- **Phase A**: Agent identity & ergonomics (A1: dual help, A2: init + local DB, A3: implicit identity, A4: profiles, A5: --brief, A6: updated state machine + failure metadata + remove ownership enforcement)
- **Phase B**: Data model enrichment (B1: structured context, B2: parent/child, B3: labels/tags + review tags, B4: typed cross-links, B5: assignee, B6: comments)
- **Phase C**: Project structure (projects table, ticket-project scoping)
- **Phase D**: Validation workflow (verified state, rejection flow, acceptance criteria)
- **Phase E**: Network service (HTTP API via axum, MCP over HTTP+SSE, ed25519 key-based auth with pre-shared token registration)
- **Phase F**: Autonomous agent support (`next` command, agent capabilities, bulk ops, stale detection)
- **Phase G**: Web dashboard (read-only UI, real-time updates, manual overrides)
