# Questions: Design Decisions & Open Items

## Agent Identity (Phase A)

1. **Config directory location**: `~/.aibuddy/` is the current plan. Should this be XDG-compliant (`~/.config/aibuddy/`)? Or should we support both with a fallback chain? Does it matter for your deployment scenarios?

> I don't know anything about this so go ahead and pick whatever would be considered standard.


2. **Identity without init**: If an agent calls `aibuddy create --title "test"` without ever running `aibuddy init`, should it error ("run init first") or silently create an anonymous/unnamed identity? The strict approach forces init; the lenient approach lets agents start immediately with a generated UUID name.

> It needs to init. It should provide a message helpful to the AI to give it instructions on what its doing wrong and what it needs to do to fix the problem.

3. **Profile storage**: Multi-agent profiles — should each profile be a separate subdirectory (`~/.aibuddy/profiles/agent-2/`) or separate config files in the same dir (`~/.aibuddy/agent-2.toml` + `agent-2.key`)? Subdirectories are cleaner but deeper paths.

> probalby sub directory. Should this be a database?

4. **Key format**: ed25519 is the plan. Should the key files be PEM-encoded (like SSH), raw bytes, or base64? PEM is human-inspectable and familiar. Raw is smaller. Does interop with any existing key infrastructure matter?

> I don't know what any of this means. Go with whatever is best based on the overall project goals. 

## Sessions (Phase A)

5. **Session persistence**: Should sessions survive process restarts? If an agent crashes and restarts, should it be able to resume a session and still get delta responses? This requires persisting session state to disk or the database. Or should sessions be ephemeral (in-memory only, lost on restart)?

> I think ephemeral. Better to err on the ai getting the context then assuming it has it when it doesn't.'

6. **Session scope**: Is a session tied to a specific agent, or could a session span multiple agents (e.g., a "team session" where several agents share context awareness)? The simple answer is per-agent, but team sessions could reduce redundant context loading in multi-agent pipelines.

> Sessions are only meant to track ai context to help with keeping that small. So it's really just meant for knowing if we've already given that particular AI that info in its current context. I'm not even 100% sure this a good idea.

7. **Delta granularity**: When we say "delta-only response," what's the unit of change? Options:
   - Field-level: "title changed from X to Y"
   - Ticket-level: "ticket 42 was modified, here's the full new version"
   - Event-level: "here are the history events since your last read"

   Field-level is most token-efficient but complex to implement. Ticket-level is simpler but less efficient. Event-level is natural since we already have append-only history.
   
   > I don't know what you mean

8. **Session expiry**: Should sessions auto-expire after inactivity? If so, what's a reasonable timeout — minutes, hours, days? Or should they only end explicitly via `aibuddy session end`?

> Maybe we don't do sessions at all'

## Dual Help System (Phase A)

9. **AI help live state**: The plan says AI help includes live state (identity status, db path, ticket counts). Should `--ai-help` hit the database to get counts, or should the TOC be purely static metadata? Hitting the DB means `--ai-help` could fail if the DB doesn't exist yet (first run). Static is safer but less useful.

> This should just be static data. I'm not sure where this idea came from. The ai specific help was just an ai version of a manual page

10. **AI help versioning**: As we add features across phases, the AI help schema will evolve. Should the AI help output include a schema version so agents can detect what fields are available? e.g., `{"schema_version": "0.2", ...}`

> Sure

## Structured Ticket Context (Phase B)

11. **Context vs artifacts**: There's potential overlap between `context.input_artifacts` (artifact IDs linked as context) and the existing `artifacts` table (files attached to tickets). Should context artifacts be a subset/view of the artifacts table, or a separate concept? My instinct: context references artifacts by ID, artifacts remain the storage layer.

> Do what makes the most sense

12. **Code refs validation**: Should `code_refs` validate that the files/commits actually exist, or is it purely informational metadata? Validation is useful but couples aibuddy to git/filesystem, which conflicts with it being a standalone tool.

> Hm that's a good question. I think it should be flexible, no validation for now. Maybe at some point we add validation at the point the ai is adding things to the context, because it shoudl be at least real for them.

13. **Context immutability**: Once ticket context is set, should it be immutable (append-only, like history) or mutable (can be updated)? Immutable is safer for audit trails but means you can't correct mistakes. Could have both: a mutable "current context" and an immutable "context history."

> Immutable, at least to the AI. We could consider human editing but for now we can leave that out.

## State Machine (Phase D)

14. **Supervisor operations**: The docs mention "except supervisor operations" for ownership bypass. What defines a supervisor? Is it a role in the agent's identity, a special flag, or a separate auth level? This needs design before Phase D/E.

> I don't understand what this is talking about. If this means like validation requirements and steps on the ticket for other agents, the roles won't be explicit in the ticket, just what the validation requirements are.

15. **Failed state re-opening**: Currently `failed` is terminal. Should there be a way to re-open a failed ticket (e.g., `failed → open` by a supervisor)? Real workflows sometimes need "retry this, we fixed the underlying issue."

> Yes, if a ticket fails a validation step, the step failed should be able to be noted, comments provided and ticket reopened. 


## Network Service (Phase E)

16. **Agent self-registration**: The plan says `aibuddy register --server <url>` sends the pubkey. Should the server auto-approve new agents (open registration), require admin approval, or use a pre-shared token for first registration? Open is easy but insecure. Approval requires a human. Pre-shared token is a middle ground.

> Pre-shared sounds good.

17. **Offline resilience**: When an agent can't reach the server, should it queue operations locally and sync when reconnected? Or should it fail fast? Queuing adds complexity but makes agents more resilient. This is especially relevant for agents running in CI/CD or flaky network environments.

> No we should assume core tech remains.

## General

18. **Migration strategy**: As we add tables and columns across phases, how should schema migrations work? Options:
    - Numbered migration files (like Rails/Django) — `migrations/002_add_projects.sql`
    - Single schema with version column — detect version, apply all missing migrations
    - Embedded in code (current approach via `migrations.rs`)

    The current single-file approach won't scale past 2-3 phases. Need a plan before Phase B.
    
    > I dunno

19. **Testing strategy for new phases**: The current tests are integration tests against in-memory SQLite. As we add more features, should we also add:
    - CLI integration tests (invoke the binary, check JSON output)?
    - MCP protocol-level tests (send JSON-RPC, check responses)?
    - Property-based tests for the state machine (random transition sequences)?

20. **Binary size / compile time**: As we add more crates (`ed25519-dalek`, `axum`, `toml`, etc.), the binary will grow. Is there a size budget? Should we use feature flags so local-only users don't pull in the HTTP stack? e.g., `cargo build --features=server` for the HTTP API.
