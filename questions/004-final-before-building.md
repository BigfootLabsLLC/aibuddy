# Questions: Final Before Building

Almost everything is decided. A few small items remain before I start executing the plan.

---

## Ticket Type Field

1. **Multiple types per ticket?** You mentioned "Maybe we accept multiple types though? I'm not sure if we consider them mutually exclusive or not." My recommendation: keep it as a single string field. If someone needs `bug` + `feature`, that's what tags are for. The type field is a quick primary classification, tags handle the nuance. Does single type work?

> Okay -- it shouldn't be a string exactly though, the schema should have a set it accepts I assume? You don't need to reply to this if that's correct.'

## State Machine — Current Code Change

2. **Ownership removal scope**: The current code has `enforce_ownership()` checks in `service.rs` that reject mutations if `claimed_by != agent`. When I implement A6, I'll remove those checks entirely — any agent can claim, release, transition, or attach to any ticket. The `claimed_by` field still exists and gets set/cleared, but it's informational, not a gate. History still records who did what. Correct?

> Yep

3. **Reopen command**: Should reopening be a new CLI command (`aibuddy reopen 42 --agent agent-1 --reason "..."`) or just a transition (`aibuddy transition 42 --to open --agent agent-1`)? A dedicated command is clearer and can enforce the required failure metadata. A transition is more consistent with the existing pattern. I'd lean toward a dedicated `reopen` command since it has special requirements (reason is mandatory, sets the reopened flag).


> Whatever makes sense


## AI Help — Scope

4. **AI help sections**: Proposed sections for the TOC:
   - `commands` — list of all commands with one-line descriptions
   - `state-machine` — transitions, terminal states, reopening rules
   - `concepts` — ownership, dependencies, artifacts, context
   - Per-command detail: `aibuddy --ai-help create`, `aibuddy --ai-help transition`, etc.

   Anything missing? Should `identity` still be a section even though we dropped sessions? It could cover init status and profile info.

> Looks good. 

## Migration

5. **V2 migration timing**: The current schema is effectively V1. Phase A6 adds `reopened` column and failure metadata columns to the tickets table. Should I implement the numbered migration system (V1→V2) as part of A6, or set it up earlier as a prerequisite step (maybe A1 or A2) so it's ready for any schema changes?

> No, nuke the current database if you need for the moment. We haven't reached a point yet where we need to worry about migration.

## That's It

If these look good, I'll start building A1 (dual help system) immediately after your answers. The full execution sequence is:

```
A1. Dual help system (--ai-help / --human-help)
A2. aibuddy init + local identity DB
A3. Implicit agent identity (--agent becomes override)
A4. Multi-agent profiles (--profile)
A5. --brief flag on get/list
A6. Updated state machine (reopen, failure metadata, remove ownership enforcement)
B1. Structured ticket context
B2. Parent/child hierarchy
B3. Labels/tags + review requirement tags
B4. Typed cross-links
B5. Assignee field
B6. Comments/notes
```
