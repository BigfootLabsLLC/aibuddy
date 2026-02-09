# Questions: Converging on Final Design

Decisions from 001 + 002 combined:

**Dropped/simplified:**
- Sessions: dropped entirely. May add caching later.
- Supervisor role: no special roles for now. Humans get elevated permissions later.
- Offline queuing: no. Fail fast.
- Ticket types (epic/bug/feature/etc.): dropped. One ticket type with parent/child/sibling relationships.

**Confirmed:**
- Local identity DB: SQLite at `~/.config/aibuddy/aibuddy-local.db`
- Failed state is reopenable (anyone can reopen, failure metadata required)
- `--brief` flag for compact output
- CLI/MCP parity maintained
- MCP tool names stay descriptive (`create_ticket`, not `create`)
- aibuddy is the final name
- Anyone can create tickets
- Review tagging for reviewer requirements (human/AI, skills)
- Plan should be a clear sequential execution path

---

## One Ticket Type — Clarifying

1. **No type field at all?** The current plan has `ticket_type: task | bug | feature | epic | spike | chore`. You said "there should just be one ticket type" with parent/child/sibling relationships. Does this mean:
   - **Remove the type field entirely** — a ticket is a ticket, differentiation comes from tags/labels and hierarchy
   - **Keep a simple type field but don't enforce behavior differences** — type is just a label, not a different schema
   
  > Oh the type is fine but it probably shouldn't change anything about the ticket itself. I guess these labels make sense to help with tracking and comprehension. Is epic a generic term in this space? Jira isn't going to sue? ;) 

   My recommendation: remove the type field, use tags instead. A ticket tagged `bug` behaves identically to one tagged `feature` — the tag is just metadata for filtering and display. This is simpler and more flexible.
> this makes sense but I think having just a loose bucket of tags doesn't scale great.  We'll keep a designated type field. Maybe we accept multiple types though? I'm not sure if we consider them mutually exlcuisve or not.


2. **Bug-specific fields**: The plan had bugs getting extra fields (`severity`, `reproduction_steps`, `affected_component`). If there's one ticket type, these would go into the structured context instead — just optional fields any ticket can have. Does that work?

> These are just optional. 

## State Machine Update

3. **Reopened state**: You suggested a `reopened` state so it's clear a ticket came back from failure. Proposed updated state machine:

   ```
   open → claimed → in_progress → review → done
                                       └──→ failed
   failed → reopened
   reopened → claimed

   any (except done/failed) → blocked
   blocked → claimed
   ```

   Or should `reopened` just be a flag/tag on the ticket rather than a full state? A separate state makes it visible in queries ("show me all reopened tickets") but adds another node to the state machine. A flag is simpler but less visible.
   
>   Oh i like the reopened as a flag. 

4. **Done as terminal**: `done` is still fully terminal — once done, a ticket can never change state again? Or should done also be reopenable for cases like "we thought this was done but it wasn't"?

> It should always be reopenable. 

## Ownership — Plain English

5. **The ownership question, simplified**: Right now, if agent-1 claims ticket 42, only agent-1 can do things to it (transition, attach artifacts, etc.). If agent-1 disappears (crashes, goes offline), ticket 42 is stuck — nobody else can touch it.

   How should we handle this?
   - **Anyone can release a stuck ticket** — `aibuddy release 42 --agent agent-2` works even if agent-2 doesn't own it (ticket goes back to open, anyone can re-claim)
   - **Only the owner or a `--force` flag** — `aibuddy release 42 --force` bypasses ownership, but normal operations are still locked
   - **Timeout-based** — tickets auto-release after N hours with no activity (Phase F stale detection does this later)
   - **Don't worry about it yet** — keep strict ownership, deal with stuck tickets manually for now

> Anyone can move tickets around. 

## Review Tags

6. **Review requirements on tickets**: You mentioned tagging what kind of review is needed. How should this work?
   - A `review_requirements` field on the ticket (structured JSON): `{"type": "human", "skills": ["security", "rust"]}`
   - Just use labels/tags: ticket gets tagged `review:human` or `review:security`
   - A dedicated `reviewer_requirements` section in the ticket context

   Tags are simpler. Structured field is more queryable. What feels right?
   
   > I think probably just text and tags. 

7. **Self-review**: Should we enforce that the agent who did the work can't also review it? Or leave that unenforced for now and let workflow conventions handle it?

> Leave unenforced. 

## Brief Output

8. **Brief format**: What should `--brief` include? My proposal:
   - `aibuddy get 42 --brief` → `{"id": 42, "title": "Fix auth", "state": "in_progress", "priority": "high", "claimed_by": "agent-1"}`
   - `aibuddy list --brief` → array of the same compact objects
   - Full output remains the default (all fields, context, etc.)

   Should `--brief` be available on all commands or just `get` and `list`?

> Whatever you think.

## Plan Structure

9. **Execution order**: You want a clear sequential plan. Based on everything decided, here's my proposed Phase A breakdown (formerly 6 items, now simplified without sessions):

   ```
   A1. Dual help system (--ai-help / --human-help)
   A2. aibuddy init + local identity DB (~/.config/aibuddy/)
   A3. Implicit agent identity (resolve from DB, --agent becomes override)
   A4. Multi-agent profiles (--profile flag)
   A5. --brief flag on get/list
   A6. Updated state machine (reopened state, failed metadata)
   ```

   And Phase B would be:
   ```
   B1. Structured ticket context (replacing JSON blobs)
   B2. Parent/child hierarchy
   B3. Labels/tags (replacing ticket types)
   B4. Typed cross-links
   B5. Comments/notes
   B6. Review requirement tags
   B7. Assignee field
   ```

   Does this ordering make sense? Any items you'd move or reprioritize?

10. **Phase A vs Phase B boundary**: A6 (updated state machine + failure metadata) could also live in Phase B since it's a data model change. Should it stay in A (so the state machine is correct before we build more on top) or move to B (keep Phase A purely about ergonomics)?
> Looks good. 
