# Questions: Follow-Ups & Deeper Design

Based on answers from 001. Decisions captured so far:
- Config: XDG-compliant (`~/.config/aibuddy/`)
- Init required before any commands (AI-friendly error message)
- Profiles as subdirectories (maybe a database — see Q1)
- Keys: PEM-encoded ed25519 (standard, inspectable)
- Sessions: ephemeral if they exist at all (see Q2-Q3)
- AI help: static structured man page with schema version, progressive TOC
- Context: immutable to AI, references artifacts by ID, no validation on code_refs for now
- Failed state: reopenable (see Q4-Q5)
- Network registration: pre-shared token, fail fast (no offline queuing)

---

## Profiles & Local State

1. **Profile database**: You asked whether profiles should be a database. This is interesting — instead of files on disk (`config.toml` + `.key` + `.pub`), a local SQLite db at `~/.config/aibuddy/aibuddy-local.db` could store agent profiles, keypairs, session data, preferences, and cached server registrations all in one place. Pros: atomic, queryable, no file format parsing. Cons: heavier than a config file for a single-agent setup. Do you want to go this direction, or keep it as flat files for simplicity?

> yes, lets do this. 

2. **Profile scope**: When an agent runs with `--profile agent-2`, what's scoped to the profile vs global? Candidates:
   - Per-profile: agent name, keypair, skills, default server
   - Global: default db path, global preferences, help schema version

   Or is everything per-profile and there's no global config at all?

> Globally we need to know which keys are assigned to which agent. The agent should be able to set a name associated with the key so we can dispaly something human readable. But we only need this for audit/tracking. We are not using this database to store anything about the agents working or using it to help figure out who should be doing what. That will be left elsehwere. This databse just tracks the work and what is required to do/validate the work. It cares who teh agents are so it can track who is modifying the tickets. 

## Sessions — Keep, Simplify, or Drop?

3. **The core problem sessions solve**: The real question is — when an agent calls `aibuddy get 42` twice in the same conversation, should the second call return less data because the agent "already knows" the ticket? The complexity is: aibuddy can't actually know what's in the agent's context window. The agent might have been compacted, or the context might have been summarized. Given this uncertainty, would you rather:
   - **Drop sessions entirely** — every response is complete, agents handle their own context management
   - **Keep it simple** — add a `--brief` flag that returns a compact summary instead of full detail (agent decides when to use it, not aibuddy)
   - **Keep sessions but minimal** — session just tracks "last seen timestamp per ticket" and adds a `changed_since_last_read: true/false` flag to responses

> Lets get rid of sessions, keep things easier. We could add a caching layer at some point later if we want.

4. **Compact output modes**: Regardless of sessions, should commands support output verbosity levels? e.g.:
   - `aibuddy get 42` — full ticket JSON
   - `aibuddy get 42 --brief` — just id, title, state, priority, claimed_by (one line)
   - `aibuddy list --brief` — compact table-like output instead of full ticket objects

   This is simpler than sessions and directly addresses token efficiency. The agent picks the verbosity it needs.
   
   > yes

## Failed State & Reopening

5. **Reopen target state**: When a failed ticket is reopened, what state does it go to? Options:
   - `failed → open` (fully reset, anyone can claim it)
   - `failed → claimed` (goes back to whoever had it, or a new assignee)
   - `failed → review` (if it failed during review, send it back for re-review after fixes)

   Or should the reopen command let you specify the target? e.g., `aibuddy reopen 42 --to open`

> back to open or maybe even a reopened so its clear its back from a failed validation.

6. **Who can reopen**: Can any agent reopen a failed ticket, or only specific agents (the original creator, a "lead" agent, a human)? You said validation requirements are on the ticket, not role-based — so does that mean any agent with the right validation credentials can reopen?

> Yeah, anyone can reopen, we don't need a ton of permissions like that yet. 

7. **Failure metadata**: When a ticket fails, should the failure record:
   - Which validation step failed?
   - Who failed it?
   - A required comment/reason?
   - Suggested next steps?

   This would make the failure actionable for whoever picks it up next.
   
   Yes, all fo that.

## Supervisor Concept — Rethinking

8. **Ownership bypass**: The current docs say "ownership is enforced on all mutations (except supervisor operations)." Based on your answer, it sounds like there shouldn't be a "supervisor role" at all. Instead, should ownership bypass be:
   - **Never allowed** — strict ownership, always
   - **Allowed via a flag** — `--force` for human operators only (not available via MCP)
   - **Allowed for specific operations** — e.g., reassigning a ticket doesn't require current ownership, but transitioning does

   Which feels right?
   
   > I sitll don't understand this concept. What are you trying to do here?

9. **Human vs agent operations**: Should humans have any special privileges compared to agents? Or is a human just another agent with a different name? Right now there's no distinction — `--agent human-dan` works the same as `--agent claude-1`. Should it stay that way?

> Humans will have elevated permissions but we can skip that for now. 

## Ticket Workflows

10. **Who creates tickets?** In your expected usage:
    - A human sets up all the tickets, agents execute them?
    - A coordinator agent decomposes work and creates sub-tickets for worker agents?
    - Agents create tickets for themselves as they discover work?
    - All of the above?

    This affects whether we need creation permissions or if any agent can create tickets freely.
    
 >   I think it could completely depend. It could be the agent in conversations like this. It could eventually be a webui, it could be an agent that reads in a spec and generates tickets, a coordinator, etc. 

11. **Epic decomposition**: Epics are "parent-only grouping tickets" in the plan. Who breaks an epic into child tasks? Is this manual (human does it) or should agents be able to decompose epics into subtasks autonomously? If autonomous, does the epic need to carry enough context for an agent to know how to break it down?

> We probably shouldn't call them epics. And I think there should just be a pretty basic organization in termss of -- there is one ticket type, and it can be a parent, a sibling, etc. we don't need custom tickets for different types. 

12. **Handoff patterns**: When agent-1 finishes a ticket and it goes to review, does it matter who reviews it? Can agent-1 review its own work (probably not)? Is the reviewer specified on the ticket, or does any agent with the right skills pick it up?

> No required reviewer setups yet. Possibly should mark whether we're expecting human or ai review though. Maybe tags or some way to markup required attributes for the reviewer (is human lol) -- that way if there is specialization in the models, we can discriminate on who should be reviewing. 

## MCP vs CLI

13. **Primary agent interface**: Are your agents primarily using aibuddy via MCP (tool calls in an AI framework) or CLI (shell commands in an agentic coding tool like Claude Code)? This affects where to invest ergonomics first. The MCP tools and CLI commands currently mirror each other 1:1 — should they diverge? e.g., MCP might benefit from batch operations that don't make sense in CLI.

> No, they should both remain parity with each other. Both are valid ways to interact. 

14. **MCP tool naming**: Current MCP tools are `create_ticket`, `get_ticket`, etc. Some MCP conventions prefer shorter names since the server name provides namespace (e.g., just `create`, `get`). Does the naming matter to you, or should we follow whatever convention makes tools most discoverable to agents?

> Most discoverable to agents. I think we want the agent to understand what it can do. 

## Practical / Near-Term

15. **First real use case**: What's the first real workflow you want to run through aibuddy? Knowing the concrete scenario would help prioritize which Phase A/B features to build first. e.g., "I want Claude Code to use aibuddy to track its own work items during a session" vs "I want multiple agents to coordinate on a codebase migration."

> I think we'll switch to using it to track future development once we get the current spec implemented. 

16. **Testing & migration (from Q19/Q18)**: You didn't answer these — should I just make the call? My recommendations:
    - **Migration**: Numbered embedded migrations (`V1`, `V2`, ...) in `migrations.rs`, applied sequentially on startup, version tracked in a `schema_version` table. Simple, no external files.
    - **Testing**: Add CLI integration tests (invoke binary, check JSON) for Phase A. Keep in-memory SQLite for unit/integration tests. Skip property-based tests for now.
    - **Binary size**: Use cargo feature flags — `default = ["cli"]`, `server` feature for axum/HTTP, `mcp` feature for rmcp. Local-only users get a smaller binary.

17. **Name**: Is "aibuddy" the final name? Just checking before we invest more in branding it throughout the codebase.

> I like it and I think it leaves htis open for future expansion. 

18. **Immediate next step**: After we finish this Q&A pass, what do you want to build first? My suggestion would be Phase A item 1 (dual help system) since it's self-contained, immediately useful, and establishes the AI-first ergonomics pattern for everything that follows.

> Yeah, the plan should be organized in the steps needed, so you can just move from step 1 -> step 2, etc. If there is any confusion about the plan, please write it out so I can approve it. But we shouldnt' have to ask at every step what's next. It should be clear until the spec is implemented. Then we can iterate. 
