# aibuddy — Machine-Native Ticket System for AI Agents

A lightweight, machine-first work coordination system for AI agents. Strict state machine, dependency tracking, append-only history, multi-agent support. Single Rust binary, CLI + MCP + HTTP interfaces.

## Why This Exists

Most agent frameworks coordinate work with linear todo lists or chat memory. That breaks under parallel execution:

- State is fragile and easy to lose
- Dependencies are implicit
- Ownership is unclear
- Recovery after failure is hard
- There is no durable record of planned vs completed work

This project replaces that with strict, durable tickets designed for agents.

## Design Goals

- Deterministic multi-agent coordination
- Durable, restart-safe state
- Cheap structured reads/writes (CLI/API/MCP)
- Clear ownership and handoff semantics
- Minimal primitives with strict behavior
- AI-first: agents are the primary users, humans observe

## Non-Goals

- Sprint planning / agile ceremony tooling
- Human discussion threads
- Story points or velocity tracking

---

## Architecture

```
aibuddy (single binary)
├── CLI layer (clap)           ─┐
├── MCP server (rmcp/stdio)     ├──→ TicketService<S: Storage>  ──→ SqliteStorage
├── HTTP API (axum) [planned]  ─┘
│
├── src/core/       Core types, state machine, service layer, errors
├── src/storage/    Storage trait + SQLite implementation
├── src/cli/        Clap structs + command handlers
└── src/mcp/        MCP server + tool handlers
```

**Core is synchronous.** rusqlite is sync, business logic has no async I/O. The MCP and HTTP layers wrap the service in `Arc<Mutex<...>>`.

### Ticket Data Model

```
Ticket
├── id, title, description
├── ticket_type: string (e.g. "task", "bug", "feature") — label only, no behavioral differences
├── priority: low | medium | high | critical
├── state: open → claimed → in_progress → review → [verified →] done | failed
├── reopened: bool flag (set when ticket comes back from done/failed)
├── creator, assignee, claimed_by
├── project_id → Project
├── parent_id → Ticket (subtask hierarchy)
├── labels/tags: [string]
├── context: structured work specification (see "Ticket Context" below)
├── created_at, updated_at
│
├── Dependencies: [{ticket_id, depends_on_id, link_type}]
├── History: append-only events
├── Artifacts: attached files/logs/patches
└── Comments: agent-to-agent notes
```

Ticket types are labels for filtering and display — they do not change ticket schema or behavior. All optional fields (severity, reproduction_steps, etc.) live in structured context and are available to any ticket regardless of type.

### State Machine

```
open → claimed → in_progress → review → [verified →] done
                                    └──→ failed

done → open (reopened flag set)
failed → open (reopened flag set, failure metadata required)

any (except done/failed) → blocked
blocked → claimed
review → claimed (rejection, with reason)
```

- All transitions are validated; invalid transitions are rejected
- Done and Failed can be reopened — ticket returns to `open` with `reopened: true` flag
- Failure metadata: which step failed, who failed it, reason (required), suggested next steps
- Ownership is tracked (via history) but **not enforced** — any agent can modify any ticket. This keeps things simple and avoids stuck tickets when agents go offline.

### Project Hierarchy

```
Project
├── id, name, description, parent_project_id
├── Tickets scoped to project
└── Subprojects (recursive)
```

Tickets always belong to a project. A default project exists for simple single-project usage.

### Ticket Relationships

Cross-linking between tickets with typed relationships:

| Link Type | Semantics | Enforcement |
|-----------|-----------|-------------|
| `parent` / `child` | Subtask hierarchy | Status rollup, depth limits |
| `blocks` / `blocked_by` | Dependency ordering | Blocks transition to `in_progress` |
| `relates_to` | Informational | None — just for context |
| `duplicates` | Duplicate marking | None — informational |

### Agent Model

- **Assignee**: suggested/intended agent, set at creation or by any agent
- **Claimed_by**: who actually picked it up and is executing
- Work context is ticket-scoped
- Outputs are attached to ticket history
- Any agent can modify any ticket (ownership tracked for audit, not enforced for permissions)
- Agent capabilities and skill matching enable autonomous routing (Phase F)
- Humans will have elevated permissions in future phases; for now, humans are just another agent

### Agent Identity

```
<config_dir>/aibuddy/
└── aibuddy-local.db     # SQLite: agent profiles, keypairs, preferences
                         # macOS: ~/Library/Application Support/aibuddy/
                         # Linux: ~/.config/aibuddy/
```

- **Local identity DB**: `aibuddy init --name agent-1` generates an ed25519 keypair and stores it alongside the agent name in a local SQLite database. All subsequent commands use this identity automatically — no `--agent` flag needed.
- **Multi-agent profiles**: Multiple agents on one machine via `--profile`. Each profile gets its own keypair and name in the local DB.
- **Identity resolution**: `--agent` flag > `AIBUDDY_AGENT` env > default profile in local DB > error with AI-friendly instructions to run `aibuddy init`.
- **Seamless local→remote**: The same keypair used for local identity becomes the authentication credential when connecting to a remote server. Zero additional setup.

### Ticket Context — Self-Contained Work Units

Tickets carry structured context so an agent can execute them without external lookups:

```
Ticket.context
├── code_refs: [{path, lines, commit, description}]
├── environment: {repo, branch, working_dir, tools}
├── acceptance_criteria: [{criterion, checkable, check_command?}]
├── prior_attempts: [{agent, summary, outcome, artifact_ids}]
├── input_artifacts: [artifact_ids]
└── custom: {freeform JSON for domain-specific data}
```

Replaces the current opaque `inputs`/`constraints`/`acceptance` JSON blobs with typed, schema-validated fields that agents can reliably parse and act on. Agent-to-agent notes are handled separately via Comments (Phase B).

---

## Current Status (v0.1 — MVP Complete)

### What's Implemented

- [x] Core types: TicketState, Priority, Ticket, TicketError, HistoryEvent
- [x] State machine with full transition validation
- [x] SQLite storage with WAL mode, foreign keys, migrations
- [x] TicketService with business logic (create, claim, release, transition, dependencies, artifacts, history)
- [x] CLI with 10 subcommands, all JSON output
- [x] MCP server over stdio with 9 tools
- [x] Ownership enforcement
- [x] Dependency blocking (blocks `in_progress` if deps not done)
- [x] Append-only history
- [x] 14 unit + integration tests

### What's Not Yet Implemented

- [ ] Dual help system (`--ai-help` progressive JSON, `--human-help` formatted text)
- [ ] Agent identity (`aibuddy init`, local SQLite DB with keypairs)
- [ ] Implicit agent identity (resolve from local DB, `--agent` becomes override)
- [ ] Multi-agent profiles (`--profile` flag)
- [ ] `--brief` flag for compact output on `get`/`list`
- [ ] Updated state machine (done/failed reopenable, failure metadata, reopened flag)
- [ ] Remove ownership enforcement (track only, don't block)
- [ ] Structured ticket context (replacing opaque JSON blobs)
- [ ] Parent/child ticket hierarchy
- [ ] Labels/tags
- [ ] Typed cross-links (only `depends_on` exists)
- [ ] Assignee (separate from claimed_by)
- [ ] Comments/notes
- [ ] Review requirement tags
- [ ] Project structure
- [ ] Verification/validation workflow
- [ ] HTTP API for multi-machine access
- [ ] Key-based authentication (ed25519 signing)
- [ ] `next` command (autonomous work assignment)
- [ ] Agent capabilities/skill matching
- [ ] Web UI (read-only dashboard)

---

## Roadmap

### Phase A: Agent Identity & Ergonomics
**Goal**: Make aibuddy self-configuring for AI agents. Zero-friction setup, persistent identity, token-efficient output.

1. **Dual help system** — Default `--help` prints a short banner directing to `--human-help` (traditional formatted docs) or `--ai-help` (structured JSON). AI help is **progressive**: the top-level `--ai-help` returns a compact table of contents (command names, section list — minimal tokens), then `aibuddy --ai-help <section|command>` drills into specifics (arg schemas, state machine rules, concepts). Includes a `schema_version` field. Agents only load the help they need. Sections: `commands`, `state-machine`, `identity`, `concepts`, plus per-command detail.

2. **`aibuddy init`** — One-time setup: creates `<config_dir>/aibuddy/aibuddy-local.db` (SQLite), generates ed25519 keypair, stores agent name + keypair in the DB. Provides an AI-friendly error message if commands are run without init. Agent identity persists across sessions and restarts.

3. **Implicit agent identity** — All commands that currently require `--agent` resolve identity automatically: `--agent` flag > `AIBUDDY_AGENT` env > default profile in local DB > error with instructions to run init. Existing `--agent` flag becomes an override, not a requirement.

4. **Multi-agent profiles** — `aibuddy init --name agent-2 --profile agent-2` creates a separate identity in the local DB. `aibuddy --profile agent-2 claim 5` or `AIBUDDY_PROFILE=agent-2`. Each profile gets its own keypair and name.

5. **`--brief` flag** — Compact output for `get` and `list` commands. `--brief` returns just id, title, state, priority, claimed_by. Full output (all fields, context, etc.) remains the default. Agent picks the verbosity it needs.

6. **Updated state machine** — Done and Failed become reopenable (`→ open` with `reopened` flag set). Failure metadata captured: which step failed, who failed it, reason (required), suggested next steps. Remove ownership enforcement from mutations — any agent can modify any ticket, ownership tracked in history for audit only.

### Phase B: Data Model Enrichment
**Goal**: Make the ticket model rich enough for real multi-agent workflows.

1. **Structured ticket context** — Replace opaque `inputs`/`constraints`/`acceptance` JSON blobs with typed, schema-validated fields: `code_refs` (file paths, line ranges, commits), `environment` (repo, branch, tools), `acceptance_criteria` (machine-checkable conditions with optional `check_command`), `prior_attempts` (what was tried, what failed), `input_artifacts` (linked artifact IDs), `custom` (freeform JSON escape hatch). Context is immutable to agents (append-only). See "Ticket Context" in Architecture for full field spec.

2. **Parent/child hierarchy** — `parent_id` on tickets. Recursive queries ("give me the whole tree under ticket 42"). Status rollup (parent surfaces "3/5 children complete"). Depth limits to prevent infinite subdivision.

3. **Labels/tags** — Freeform tags for categorization beyond type/priority. Filter by tag in queries. Review requirements expressed as tags (e.g., `review:human`, `review:security`).

4. **Typed cross-links** — Expand the `dependencies` table to support `blocks`, `relates_to`, `duplicates` link types with a `link_type` column. Query: "everything related to ticket 42 in any direction."

5. **Assignee field** — Separate from `claimed_by`. A coordinator can assign work without the agent having claimed it yet.

6. **Comments/notes** — Structured comments distinct from history. Agents leave notes for other agents ("tried approach X, didn't work because Y").

### Phase C: Project Structure
**Goal**: Organize work into projects for multi-project environments.

1. **Projects table** — `id`, `name`, `description`, `parent_project_id`. Hierarchical.

2. **Ticket-project association** — Every ticket belongs to a project. Default project for backward compatibility.

3. **Project-scoped queries** — `aibuddy list --project backend/auth`. All CLI/MCP commands accept optional project scope.

### Phase D: Validation Workflow
**Goal**: Support review and verification by different agents or humans.

1. **Configurable review stages** — Add `verified` state between `review` and `done`. Support for multi-stage review pipelines.

2. **Rejection flow** — `review → claimed` with a reason, so the worker can fix and resubmit. History records the rejection.

3. **Acceptance criteria checking** — The structured `acceptance_criteria` from Phase B becomes machine-checkable. Validators can run `check_command` and mark individual criteria as pass/fail.

4. **Verified_by field** — Who signed off on the work. Can be a different agent or a human.

### Phase E: Network Service (Multi-Machine)
**Goal**: Multiple agents on different machines share one ticket server.

1. **HTTP/REST API** — `axum`-based, wrapping the same `TicketService`. JSON in/out, same semantics as CLI.

2. **MCP over HTTP+SSE** — rmcp supports this. Agents on remote machines use the same MCP protocol they'd use locally.

3. **Real-time updates** — SSE or WebSocket stream of ticket mutations. Agents subscribe to changes relevant to them.

4. **Key-based authentication** — The ed25519 keypair from `aibuddy init` (Phase A) becomes the auth credential. Agents sign requests with their private key, server verifies with registered public key. `aibuddy register --server https://tracker.internal` sends pubkey to server. No tokens, no OAuth, no human in the loop. Agent identity = public key fingerprint.

5. **`aibuddy serve`** — Starts the HTTP server. Replaces `serve-mcp` for networked deployments (stdio MCP still available for local use).

### Phase F: Autonomous Agent Support
**Goal**: Agents can self-organize without human dispatching.

1. **`next` command** — `aibuddy next` returns the highest-priority unblocked ticket matching the agent's skills. Uses implicit identity from Phase A — no `--agent` flag needed. The killer feature for autonomous operation.

2. **Agent capabilities registry** — Agents register skills at `init` time: `aibuddy init --name agent-1 --skills rust,testing,frontend`. Tickets have `required_skills` tags. `next` matches skills to open tickets.

3. **Bulk operations** — "Transition all children of ticket 42 to blocked." "Reassign all of agent-1's tickets to agent-2" (agent went offline).

4. **Stale ticket detection** — Surface tickets that have been `in_progress` too long with no activity. Optional auto-release policy.

5. **Time tracking** — `started_at`, `completed_at` derived from history. Duration per state. SLA warnings.

### Phase G: Web Dashboard
**Goal**: Humans can observe agent work without interfering.

1. **Read-only web UI** — View projects, tickets, history, dependency graphs. Built with a lightweight frontend (htmx or similar) served by the HTTP API.

2. **Real-time updates** — Dashboard updates live as agents work.

3. **Manual overrides** — Humans can reassign, unblock, or close tickets through the UI when needed.

---

## Tech Stack

| Concern | Crate | Notes |
|---------|-------|-------|
| CLI | `clap` 4.x (derive) | Git-style subcommands |
| SQLite | `rusqlite` 0.32+ (bundled) | Compiles SQLite into the binary |
| Serialization | `serde` + `serde_json` | JSON in/out everywhere |
| Errors (lib) | `thiserror` 2.x | Typed error enum |
| Errors (bin) | `anyhow` 1.x | CLI error propagation |
| Async | `tokio` 1.x | Required by MCP/HTTP layers |
| MCP | `rmcp` 0.14+ | `#[tool_router]` / `#[tool_handler]` macros |
| Schemas | `schemars` 1.x | Auto JSON schemas for MCP tool params |
| Time | `chrono` 0.4 | ISO 8601 timestamps |
| Crypto (planned) | `ed25519-dalek` + `rand` | Agent keypair generation + request signing |
| Identity (planned) | `rusqlite` (shared) | `<config_dir>/aibuddy/aibuddy-local.db` for profiles/keys |
| HTTP (planned) | `axum` | REST API + SSE |
| Web UI (planned) | TBD | Likely htmx or lightweight SPA |

## Guiding Principle

The system should be strict and boring in the same way Git is strict and boring: simple primitives that make complex collaboration reliable.
