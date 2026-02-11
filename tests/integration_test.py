#!/usr/bin/env python3
"""
Integration test harness for aibuddy.

Simulates multiple AI agents interacting with aibuddy via CLI,
exercising all features end-to-end. Run from the project root:

    python3 tests/integration_test.py

Requires aibuddy to be built (cargo build).
"""

import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

# Find the binary
PROJECT_ROOT = Path(__file__).parent.parent
BINARY = PROJECT_ROOT / "target" / "debug" / "aibuddy"

if not BINARY.exists():
    print(f"ERROR: Binary not found at {BINARY}. Run 'cargo build' first.")
    sys.exit(1)

# Test state
passed = 0
failed = 0
errors = []


def run(args: list[str], db: str, expect_fail: bool = False) -> dict | list | str:
    """Run an aibuddy command and return parsed JSON output."""
    env = os.environ.copy()
    env["AIBUDDY_DB"] = db
    result = subprocess.run(
        [str(BINARY)] + args,
        capture_output=True,
        text=True,
        env=env,
    )
    if expect_fail:
        if result.returncode == 0:
            raise AssertionError(f"Expected failure but got success: {args}")
        # Error output might be on stderr
        return result.stderr or result.stdout
    if result.returncode != 0:
        raise AssertionError(
            f"Command failed: {args}\nstdout: {result.stdout}\nstderr: {result.stderr}"
        )
    try:
        return json.loads(result.stdout)
    except json.JSONDecodeError:
        return result.stdout.strip()


def check(name: str, condition: bool, detail: str = ""):
    """Record a test result."""
    global passed, failed
    if condition:
        passed += 1
        print(f"  PASS: {name}")
    else:
        failed += 1
        msg = f"  FAIL: {name}"
        if detail:
            msg += f" -- {detail}"
        print(msg)
        errors.append(name)


def test_basic_lifecycle(db: str):
    """Test create, claim, transition through full lifecycle."""
    print("\n== Basic Lifecycle ==")

    # Agent Alpha creates a ticket
    t = run(["create", "--title", "Fix login bug", "--description", "Users can't log in",
             "--ticket-type", "bug", "--priority", "high", "--creator", "alpha"], db)
    check("create returns ticket", isinstance(t, dict) and "id" in t)
    check("create sets state to open", t["state"] == "open")
    check("create sets priority", t["priority"] == "high")
    check("create sets type", t["ticket_type"] == "bug")
    ticket_id = t["id"]

    # Agent Beta claims it
    t = run(["claim", str(ticket_id), "--agent", "beta"], db)
    check("claim sets state to claimed", t["state"] == "claimed")
    check("claim sets claimed_by", t["claimed_by"] == "beta")

    # Beta transitions through the pipeline
    t = run(["transition", str(ticket_id), "--to", "in_progress", "--agent", "beta"], db)
    check("transition to in_progress", t["state"] == "in_progress")

    t = run(["transition", str(ticket_id), "--to", "review", "--agent", "beta"], db)
    check("transition to review", t["state"] == "review")

    t = run(["transition", str(ticket_id), "--to", "done", "--agent", "beta"], db)
    check("transition to done", t["state"] == "done")

    # Check history
    history = run(["history", str(ticket_id)], db)
    check("history has 5 entries", len(history) == 5,
          f"got {len(history)}")
    event_types = [h["event_type"] for h in history]
    check("history events correct", event_types == ["created", "claimed", "transition", "transition", "transition"])


def test_list_and_filter(db: str):
    """Test listing and filtering tickets."""
    print("\n== List & Filter ==")

    run(["create", "--title", "Task A", "--priority", "high", "--creator", "alpha"], db)
    run(["create", "--title", "Task B", "--priority", "low", "--creator", "beta"], db)
    run(["create", "--title", "Task C", "--priority", "high", "--creator", "alpha"], db)

    all_tickets = run(["list"], db)
    check("list returns all tickets", len(all_tickets) == 3)

    high = run(["list", "--priority", "high"], db)
    check("filter by priority", len(high) == 2)

    by_creator = run(["list", "--creator", "alpha"], db)
    check("filter by creator", len(by_creator) == 2)

    # Brief output
    brief = run(["list", "--brief"], db)
    check("brief output has limited fields", all(
        set(t.keys()) == {"id", "title", "state", "priority", "claimed_by"}
        for t in brief
    ))

    # Get by ID
    t = run(["get", "1"], db)
    check("get by id", t["title"] == "Task A")

    brief_single = run(["get", "1", "--brief"], db)
    check("get brief", set(brief_single.keys()) == {"id", "title", "state", "priority", "claimed_by"})


def test_release(db: str):
    """Test claiming and releasing."""
    print("\n== Claim & Release ==")

    run(["create", "--title", "Releasable", "--creator", "alpha"], db)
    run(["claim", "1", "--agent", "alpha"], db)
    t = run(["release", "1", "--agent", "alpha"], db)
    check("release sets state to open", t["state"] == "open")
    check("release clears claimed_by", t["claimed_by"] is None)


def test_dependencies(db: str):
    """Test dependency blocking."""
    print("\n== Dependencies ==")

    run(["create", "--title", "Prerequisite", "--creator", "alpha"], db)
    run(["create", "--title", "Dependent", "--creator", "alpha"], db)
    run(["depend", "2", "--depends-on", "1"], db)

    # Claim ticket 2 and try to advance (should fail)
    run(["claim", "2", "--agent", "beta"], db)
    output = run(["transition", "2", "--to", "in_progress", "--agent", "beta"], db, expect_fail=True)
    check("dependency blocks transition", "dependency_blocked" in output.lower() or "blocked" in output.lower())

    # Complete prerequisite
    run(["claim", "1", "--agent", "alpha"], db)
    run(["transition", "1", "--to", "in_progress", "--agent", "alpha"], db)
    run(["transition", "1", "--to", "review", "--agent", "alpha"], db)
    run(["transition", "1", "--to", "done", "--agent", "alpha"], db)

    # Now dependent can advance
    t = run(["transition", "2", "--to", "in_progress", "--agent", "beta"], db)
    check("dependency unblocked after completion", t["state"] == "in_progress")


def test_failure_and_reopen(db: str):
    """Test failure requires reason, and reopening from done/failed."""
    print("\n== Failure & Reopen ==")

    run(["create", "--title", "Flaky task", "--creator", "alpha"], db)
    run(["claim", "1", "--agent", "alpha"], db)
    run(["transition", "1", "--to", "in_progress", "--agent", "alpha"], db)
    run(["transition", "1", "--to", "review", "--agent", "alpha"], db)

    # Fail without reason should error
    output = run(["transition", "1", "--to", "failed", "--agent", "alpha"], db, expect_fail=True)
    check("fail without reason errors", "reason" in output.lower())

    # Fail with reason
    t = run(["transition", "1", "--to", "failed", "--agent", "alpha",
             "--reason", "Tests failed on CI"], db)
    check("fail with reason succeeds", t["state"] == "failed")

    # Reopen from failed
    t = run(["transition", "1", "--to", "open", "--agent", "alpha",
             "--reason", "Retrying after fix"], db)
    check("reopen from failed", t["state"] == "open")
    check("reopened flag set", t["reopened"] is True)
    check("claimed_by cleared on reopen", t["claimed_by"] is None)

    # Create another, drive to done, then reopen
    run(["create", "--title", "Completeable", "--creator", "beta"], db)
    run(["claim", "2", "--agent", "beta"], db)
    run(["transition", "2", "--to", "in_progress", "--agent", "beta"], db)
    run(["transition", "2", "--to", "review", "--agent", "beta"], db)
    run(["transition", "2", "--to", "done", "--agent", "beta"], db)
    t = run(["transition", "2", "--to", "open", "--agent", "beta",
             "--reason", "Found regression"], db)
    check("reopen from done", t["state"] == "open")
    check("reopened flag on done->open", t["reopened"] is True)


def test_no_ownership_enforcement(db: str):
    """Test that any agent can modify any ticket."""
    print("\n== No Ownership Enforcement ==")

    run(["create", "--title", "Anyone can touch", "--creator", "alpha"], db)
    run(["claim", "1", "--agent", "alpha"], db)

    # Beta transitions alpha's claimed ticket
    t = run(["transition", "1", "--to", "in_progress", "--agent", "beta"], db)
    check("other agent can transition", t["state"] == "in_progress")

    # Gamma continues
    t = run(["transition", "1", "--to", "review", "--agent", "gamma"], db)
    check("third agent can transition", t["state"] == "review")


def test_parent_child(db: str):
    """Test parent/child hierarchy."""
    print("\n== Parent/Child Hierarchy ==")

    parent = run(["create", "--title", "Epic", "--ticket-type", "epic", "--creator", "alpha"], db)
    pid = parent["id"]

    run(["create", "--title", "Task 1", "--parent", str(pid), "--creator", "alpha"], db)
    run(["create", "--title", "Task 2", "--parent", str(pid), "--creator", "alpha"], db)
    run(["create", "--title", "Subtask 1.1", "--parent", "2", "--creator", "beta"], db)

    children = run(["children", str(pid)], db)
    check("direct children count", len(children) == 2, f"got {len(children)}")

    subtree = run(["children", str(pid), "--recursive"], db)
    check("recursive subtree count", len(subtree) == 3, f"got {len(subtree)}")

    # Brief output
    brief = run(["children", str(pid), "--brief"], db)
    required = {"id", "title", "state", "priority", "claimed_by"}
    allowed = required | {"parent_id", "depends_on", "project_id"}
    check("children brief output", all(
        required <= set(t.keys()) <= allowed
        for t in brief
    ))

    # Check parent_id is set
    child = run(["get", "2"], db)
    check("parent_id set on child", child["parent_id"] == pid)


def test_depth_limit(db: str):
    """Test that parent/child depth is limited."""
    print("\n== Depth Limit ==")

    # Create chain of 6 levels (root + 5 children = depth 5, allowed)
    parent_id = None
    for i in range(6):
        args = ["create", "--title", f"Level {i}", "--creator", "alpha"]
        if parent_id:
            args += ["--parent", str(parent_id)]
        t = run(args, db)
        parent_id = t["id"]

    # One more should fail (depth 6 exceeds limit)
    output = run(["create", "--title", "Too deep", "--parent", str(parent_id),
                   "--creator", "alpha"], db, expect_fail=True)
    check("depth limit enforced", "depth" in output.lower())


def test_tags(db: str):
    """Test tag operations."""
    print("\n== Tags ==")

    run(["create", "--title", "Tagged ticket", "--creator", "alpha"], db)
    run(["create", "--title", "Other ticket", "--creator", "alpha"], db)

    t = run(["add-tag", "1", "--tag", "review:human", "--agent", "alpha"], db)
    check("add tag", "review:human" in t["tags"])

    run(["add-tag", "1", "--tag", "urgent", "--agent", "alpha"], db)
    run(["add-tag", "2", "--tag", "urgent", "--agent", "beta"], db)

    # Filter by tag
    urgent = run(["list", "--tag", "urgent"], db)
    check("filter by tag", len(urgent) == 2)

    review = run(["list", "--tag", "review:human"], db)
    check("filter by specific tag", len(review) == 1)
    check("correct ticket filtered", review[0]["title"] == "Tagged ticket")

    # Remove tag
    t = run(["remove-tag", "1", "--tag", "urgent", "--agent", "alpha"], db)
    check("remove tag", "urgent" not in t["tags"])
    check("other tag preserved", "review:human" in t["tags"])


def test_links(db: str):
    """Test typed cross-links."""
    print("\n== Typed Links ==")

    run(["create", "--title", "A", "--creator", "alpha"], db)
    run(["create", "--title", "B", "--creator", "alpha"], db)
    run(["create", "--title", "C", "--creator", "alpha"], db)

    links = run(["link", "1", "--target", "2", "--link-type", "blocks", "--agent", "alpha"], db)
    check("add link returns links", len(links) >= 1)

    run(["link", "1", "--target", "3", "--link-type", "relates_to", "--agent", "alpha"], db)
    run(["link", "2", "--target", "3", "--link-type", "duplicates", "--agent", "beta"], db)

    links = run(["links", "1"], db)
    check("links for ticket 1", len(links) == 2, f"got {len(links)}")

    links = run(["links", "3"], db)
    check("links for ticket 3 (as target)", len(links) == 2, f"got {len(links)}")

    # Unlink
    run(["unlink", "1", "--target", "2", "--link-type", "blocks", "--agent", "alpha"], db)
    links = run(["links", "1"], db)
    check("unlink removes link", len(links) == 1, f"got {len(links)}")


def test_assignee(db: str):
    """Test assignee field (separate from claimed_by)."""
    print("\n== Assignee ==")

    t = run(["create", "--title", "Assigned task", "--creator", "alpha",
             "--assignee", "beta"], db)
    check("create with assignee", t.get("assignee") == "beta")

    # Reassign
    t = run(["assign", "1", "--to", "gamma", "--agent", "alpha"], db)
    check("reassign", t.get("assignee") == "gamma")

    # Filter by assignee
    run(["create", "--title", "Unassigned", "--creator", "alpha"], db)
    assigned = run(["list", "--assignee", "gamma"], db)
    check("filter by assignee", len(assigned) == 1)
    check("correct ticket", assigned[0]["title"] == "Assigned task")

    # Unassign
    t = run(["assign", "1", "--agent", "alpha"], db)
    check("unassign", t.get("assignee") is None)


def test_comments(db: str):
    """Test comments/notes."""
    print("\n== Comments ==")

    run(["create", "--title", "Commentable", "--creator", "alpha"], db)

    c = run(["comment", "1", "--content", "Started investigating the issue", "--agent", "alpha"], db)
    check("add comment returns comment", c["content"] == "Started investigating the issue")
    check("comment has agent", c["agent_id"] == "alpha")

    run(["comment", "1", "--content", "Found root cause in auth module", "--agent", "beta"], db)
    run(["comment", "1", "--content", "Fix deployed, needs verification", "--agent", "alpha"], db)

    comments = run(["comments", "1"], db)
    check("list comments", len(comments) == 3)
    check("comments ordered", comments[0]["content"] == "Started investigating the issue")
    check("different agents", comments[1]["agent_id"] == "beta")


def test_artifacts(db: str):
    """Test artifact attachment."""
    print("\n== Artifacts ==")

    run(["create", "--title", "Artifact ticket", "--creator", "alpha"], db)

    result = run(["attach", "1", "--kind", "log", "--content", "Error: NullPointerException at line 42",
                   "--agent", "alpha"], db)
    check("attach artifact", result["artifact_id"] == 1)
    check("artifact linked to ticket", result["ticket_id"] == 1)

    result = run(["attach", "1", "--kind", "patch",
                   "--content", "diff: a/src/main.rs vs b/src/main.rs",
                   "--agent", "beta"], db)
    check("second artifact", result["artifact_id"] == 2)


def test_context(db: str):
    """Test structured context (append-only)."""
    print("\n== Context ==")

    run(["create", "--title", "Context ticket", "--creator", "alpha"], db)

    ctx1 = json.dumps({
        "code_refs": [{"path": "src/main.rs", "lines": "10-20", "description": "entry point"}],
        "environment": {"repo": "/repo", "branch": "main"},
    })
    t = run(["update-context", "1", "--context", ctx1, "--agent", "alpha"], db)
    check("context set", t["context"] is not None)
    check("code_refs set", len(t["context"]["code_refs"]) == 1)
    check("environment set", t["context"]["environment"]["repo"] == "/repo")

    # Append more code_refs
    ctx2 = json.dumps({
        "code_refs": [{"path": "src/lib.rs", "description": "library root"}],
    })
    t = run(["update-context", "1", "--context", ctx2, "--agent", "beta"], db)
    check("code_refs appended", len(t["context"]["code_refs"]) == 2)
    check("environment preserved", t["context"]["environment"]["repo"] == "/repo")

    # Try to overwrite environment (should fail)
    ctx3 = json.dumps({
        "environment": {"repo": "/other"},
    })
    output = run(["update-context", "1", "--context", ctx3, "--agent", "alpha"], db, expect_fail=True)
    check("environment immutable", "immutable" in output.lower() or "already set" in output.lower())


def test_blocked_state(db: str):
    """Test blocked state transitions."""
    print("\n== Blocked State ==")

    run(["create", "--title", "Blockable", "--creator", "alpha"], db)
    run(["claim", "1", "--agent", "alpha"], db)

    # Block from claimed
    t = run(["transition", "1", "--to", "blocked", "--agent", "alpha"], db)
    check("block from claimed", t["state"] == "blocked")

    # Unblock back to claimed
    t = run(["claim", "1", "--agent", "alpha"], db)
    check("unblock via claim", t["state"] == "claimed")

    # Block from in_progress
    run(["transition", "1", "--to", "in_progress", "--agent", "alpha"], db)
    t = run(["transition", "1", "--to", "blocked", "--agent", "alpha"], db)
    check("block from in_progress", t["state"] == "blocked")

    # Create another ticket, advance to review and block
    run(["create", "--title", "Review blockable", "--creator", "beta"], db)
    run(["claim", "2", "--agent", "beta"], db)
    run(["transition", "2", "--to", "in_progress", "--agent", "beta"], db)
    run(["transition", "2", "--to", "review", "--agent", "beta"], db)
    t = run(["transition", "2", "--to", "blocked", "--agent", "beta"], db)
    check("block from review", t["state"] == "blocked")


def test_invalid_transitions(db: str):
    """Test that invalid state transitions are rejected."""
    print("\n== Invalid Transitions ==")

    run(["create", "--title", "Bad transitions", "--creator", "alpha"], db)

    # Can't go directly to in_progress from open
    output = run(["transition", "1", "--to", "in_progress", "--agent", "alpha"], db, expect_fail=True)
    check("open -> in_progress blocked", "invalid" in output.lower())

    # Can't go directly to review from open
    output = run(["transition", "1", "--to", "review", "--agent", "alpha"], db, expect_fail=True)
    check("open -> review blocked", "invalid" in output.lower())

    # Can't go directly to done from open
    output = run(["transition", "1", "--to", "done", "--agent", "alpha"], db, expect_fail=True)
    check("open -> done blocked", "invalid" in output.lower())


def test_multi_agent_workflow(db: str):
    """Simulate a realistic multi-agent workflow."""
    print("\n== Multi-Agent Workflow ==")

    # Architect creates an epic with subtasks
    epic = run(["create", "--title", "Implement auth system", "--ticket-type", "epic",
                 "--priority", "critical", "--creator", "architect"], db)
    eid = epic["id"]

    tasks = []
    for title in ["Design auth schema", "Implement JWT tokens", "Add login endpoint", "Write auth tests"]:
        t = run(["create", "--title", title, "--parent", str(eid), "--creator", "architect"], db)
        tasks.append(t["id"])

    # Set up dependencies: JWT depends on schema, endpoint depends on JWT, tests depend on endpoint
    run(["depend", str(tasks[1]), "--depends-on", str(tasks[0])], db)
    run(["depend", str(tasks[2]), "--depends-on", str(tasks[1])], db)
    run(["depend", str(tasks[3]), "--depends-on", str(tasks[2])], db)

    # Tag the epic
    run(["add-tag", str(eid), "--tag", "milestone:v1", "--agent", "architect"], db)

    # Assign tasks
    run(["assign", str(tasks[0]), "--to", "backend-1", "--agent", "architect"], db)
    run(["assign", str(tasks[1]), "--to", "backend-1", "--agent", "architect"], db)
    run(["assign", str(tasks[2]), "--to", "backend-2", "--agent", "architect"], db)
    run(["assign", str(tasks[3]), "--to", "qa-agent", "--agent", "architect"], db)

    # backend-1 works on schema design
    run(["claim", str(tasks[0]), "--agent", "backend-1"], db)
    run(["comment", str(tasks[0]), "--content", "Starting schema design", "--agent", "backend-1"], db)
    run(["transition", str(tasks[0]), "--to", "in_progress", "--agent", "backend-1"], db)

    # Attach artifact
    run(["attach", str(tasks[0]), "--kind", "output",
         "--content", "CREATE TABLE users (id UUID, email TEXT, hash TEXT)",
         "--agent", "backend-1"], db)

    run(["transition", str(tasks[0]), "--to", "review", "--agent", "backend-1"], db)
    run(["comment", str(tasks[0]), "--content", "Schema looks good, approved",
         "--agent", "architect"], db)
    run(["transition", str(tasks[0]), "--to", "done", "--agent", "architect"], db)

    # backend-1 moves to JWT (dependency now satisfied)
    run(["claim", str(tasks[1]), "--agent", "backend-1"], db)
    t = run(["transition", str(tasks[1]), "--to", "in_progress", "--agent", "backend-1"], db)
    check("dependency chain works", t["state"] == "in_progress")

    # Meanwhile, backend-2 tries to start endpoint (dependency not ready)
    run(["claim", str(tasks[2]), "--agent", "backend-2"], db)
    output = run(["transition", str(tasks[2]), "--to", "in_progress", "--agent", "backend-2"], db,
                  expect_fail=True)
    check("chained dependency blocks", "blocked" in output.lower())

    # Complete JWT
    run(["transition", str(tasks[1]), "--to", "review", "--agent", "backend-1"], db)
    run(["transition", str(tasks[1]), "--to", "done", "--agent", "backend-1"], db)

    # Now endpoint can proceed
    t = run(["transition", str(tasks[2]), "--to", "in_progress", "--agent", "backend-2"], db)
    check("chained dependency unblocked", t["state"] == "in_progress")

    # Endpoint fails during review
    run(["transition", str(tasks[2]), "--to", "review", "--agent", "backend-2"], db)
    run(["transition", str(tasks[2]), "--to", "failed", "--agent", "architect",
         "--reason", "Missing rate limiting"], db)

    # Reopen and fix
    run(["transition", str(tasks[2]), "--to", "open", "--agent", "architect",
         "--reason", "Add rate limiting then re-review"], db)
    t = run(["get", str(tasks[2])], db)
    check("reopened flag after failure", t["reopened"] is True)

    # Re-claim and complete
    run(["claim", str(tasks[2]), "--agent", "backend-2"], db)
    run(["transition", str(tasks[2]), "--to", "in_progress", "--agent", "backend-2"], db)
    run(["transition", str(tasks[2]), "--to", "review", "--agent", "backend-2"], db)
    run(["transition", str(tasks[2]), "--to", "done", "--agent", "backend-2"], db)

    # QA agent writes tests
    run(["claim", str(tasks[3]), "--agent", "qa-agent"], db)
    t = run(["transition", str(tasks[3]), "--to", "in_progress", "--agent", "qa-agent"], db)
    check("qa can start after endpoint done", t["state"] == "in_progress")

    run(["transition", str(tasks[3]), "--to", "review", "--agent", "qa-agent"], db)
    run(["transition", str(tasks[3]), "--to", "done", "--agent", "qa-agent"], db)

    # Verify final state
    subtree = run(["children", str(eid), "--recursive"], db)
    done_count = sum(1 for t in subtree if t["state"] == "done")
    check("all subtasks done", done_count == 4, f"got {done_count}/4")

    # Cross-link the related tasks
    run(["link", str(tasks[1]), "--target", str(tasks[2]), "--link-type", "relates_to",
         "--agent", "architect"], db)
    links = run(["links", str(tasks[1])], db)
    check("cross-link created", len(links) >= 1)

    # Verify history depth
    history = run(["history", str(tasks[2])], db)
    check("rich history for reworked task", len(history) >= 8,
          f"got {len(history)} events")


def test_update_ticket(db: str):
    """Test updating ticket fields."""
    print("\n== Update Ticket ==")

    run(["create", "--title", "Original title", "--description", "Old desc",
         "--priority", "low", "--ticket-type", "task", "--creator", "alpha"], db)

    # Update title
    t = run(["update", "1", "--title", "New title", "--agent", "alpha"], db)
    check("update title", t["title"] == "New title")
    check("description preserved", t["description"] == "Old desc")

    # Update priority and description
    t = run(["update", "1", "--priority", "critical", "--description", "New desc", "--agent", "alpha"], db)
    check("update priority", t["priority"] == "critical")
    check("update description", t["description"] == "New desc")
    check("title preserved", t["title"] == "New title")

    # Update type
    t = run(["update", "1", "--ticket-type", "bug", "--agent", "beta"], db)
    check("update type", t["ticket_type"] == "bug")

    # History records updates
    history = run(["history", "1"], db)
    update_events = [h for h in history if h["event_type"] == "updated"]
    check("update history recorded", len(update_events) == 3, f"got {len(update_events)}")


def test_delete_ticket(db: str):
    """Test deleting tickets."""
    print("\n== Delete Ticket ==")

    run(["create", "--title", "To delete", "--creator", "alpha"], db)
    run(["create", "--title", "To keep", "--creator", "alpha"], db)

    # Add some related data
    run(["add-tag", "1", "--tag", "temp", "--agent", "alpha"], db)
    run(["comment", "1", "--content", "will be deleted", "--agent", "alpha"], db)

    # Delete
    result = run(["delete", "1", "--agent", "alpha"], db)
    check("delete returns confirmation", result["deleted"] == 1)

    # Verify gone
    output = run(["get", "1"], db, expect_fail=True)
    check("deleted ticket not found", "not_found" in output.lower() or "not found" in output.lower())

    # Other ticket still exists
    t = run(["get", "2"], db)
    check("other ticket preserved", t["title"] == "To keep")

    # Can't delete parent with children
    run(["create", "--title", "Parent", "--creator", "alpha"], db)
    run(["create", "--title", "Child", "--parent", "3", "--creator", "alpha"], db)
    output = run(["delete", "3", "--agent", "alpha"], db, expect_fail=True)
    check("delete parent with children blocked", "children" in output.lower())


def test_validation_workflow(db: str):
    """Test requires_validation, verified state, rejection flow, and criterion marking."""
    print("\n== Validation Workflow ==")

    # Create ticket with --requires-validation
    t = run(["create", "--title", "Needs review", "--creator", "alpha", "--requires-validation"], db)
    check("requires_validation set", t["requires_validation"] is True)
    check("verified_by initially null", t.get("verified_by") is None)

    # Drive to review
    run(["claim", str(t["id"]), "--agent", "alpha"], db)
    run(["transition", str(t["id"]), "--to", "in_progress", "--agent", "alpha"], db)
    run(["transition", str(t["id"]), "--to", "review", "--agent", "alpha"], db)

    # review → done should fail (requires validation)
    output = run(["transition", str(t["id"]), "--to", "done", "--agent", "alpha"], db, expect_fail=True)
    check("review→done blocked when requires_validation", "validation" in output.lower())

    # review → verified should succeed
    t = run(["transition", str(t["id"]), "--to", "verified", "--agent", "reviewer"], db)
    check("transition to verified", t["state"] == "verified")
    check("verified_by set", t["verified_by"] == "reviewer")

    # verified → done should succeed
    t = run(["transition", str(t["id"]), "--to", "done", "--agent", "alpha"], db)
    check("verified→done succeeds", t["state"] == "done")

    # Check history for verified event
    history = run(["history", str(t["id"])], db)
    verified_events = [h for h in history if h["event_type"] == "verified"]
    check("verified event in history", len(verified_events) == 1)


def test_rejection_flow(db: str):
    """Test review → claimed rejection with reason."""
    print("\n== Rejection Flow ==")

    run(["create", "--title", "Rejectable", "--creator", "alpha"], db)
    run(["claim", "1", "--agent", "alpha"], db)
    run(["transition", "1", "--to", "in_progress", "--agent", "alpha"], db)
    run(["transition", "1", "--to", "review", "--agent", "alpha"], db)

    # Reject without reason should fail
    output = run(["transition", "1", "--to", "claimed", "--agent", "reviewer"], db, expect_fail=True)
    check("rejection requires reason", "reason" in output.lower())

    # Reject with reason should succeed
    t = run(["transition", "1", "--to", "claimed", "--agent", "reviewer",
             "--reason", "Missing error handling"], db)
    check("rejection succeeds with reason", t["state"] == "claimed")

    # Check history for rejected event
    history = run(["history", "1"], db)
    rejected = [h for h in history if h["event_type"] == "rejected"]
    check("rejected event in history", len(rejected) == 1)
    check("rejected reason in history", rejected[0]["reason"] == "Missing error handling")

    # Can continue working after rejection
    run(["transition", "1", "--to", "in_progress", "--agent", "alpha"], db)
    run(["transition", "1", "--to", "review", "--agent", "alpha"], db)
    t = run(["transition", "1", "--to", "done", "--agent", "reviewer"], db)
    check("can complete after rejection", t["state"] == "done")


def test_no_validation_skip_to_done(db: str):
    """Test that tickets without requires_validation can go directly to done."""
    print("\n== No Validation Skip to Done ==")

    t = run(["create", "--title", "Simple task", "--creator", "alpha"], db)
    check("requires_validation defaults false", t["requires_validation"] is False)

    run(["claim", "1", "--agent", "alpha"], db)
    run(["transition", "1", "--to", "in_progress", "--agent", "alpha"], db)
    run(["transition", "1", "--to", "review", "--agent", "alpha"], db)
    t = run(["transition", "1", "--to", "done", "--agent", "alpha"], db)
    check("review→done ok without validation", t["state"] == "done")


def test_criterion_marking(db: str):
    """Test acceptance criteria pass/fail marking."""
    print("\n== Criterion Marking ==")

    run(["create", "--title", "Criterion test", "--creator", "alpha"], db)

    # Add acceptance criteria
    ctx = json.dumps({
        "acceptance_criteria": [
            {"criterion": "Tests pass", "checkable": True},
            {"criterion": "Docs updated", "checkable": False},
            {"criterion": "No regressions", "checkable": True},
        ]
    })
    run(["update-context", "1", "--context", ctx, "--agent", "alpha"], db)

    # Mark first criterion as passed
    t = run(["mark-criterion", "1", "--index", "0", "--met", "true", "--agent", "reviewer"], db)
    ac = t["context"]["acceptance_criteria"]
    check("criterion 0 marked met", ac[0]["met"] is True)
    check("criterion 1 unchanged", ac[1].get("met") is None)

    # Mark second as failed
    t = run(["mark-criterion", "1", "--index", "1", "--met", "false", "--agent", "reviewer"], db)
    ac = t["context"]["acceptance_criteria"]
    check("criterion 0 still met", ac[0]["met"] is True)
    check("criterion 1 marked not met", ac[1]["met"] is False)

    # Out of range
    output = run(["mark-criterion", "1", "--index", "10", "--met", "true", "--agent", "a"], db,
                  expect_fail=True)
    check("out of range criterion errors", "range" in output.lower() or "immutable" in output.lower())


def test_verified_blocked(db: str):
    """Test verified → blocked → claimed cycle."""
    print("\n== Verified → Blocked ==")

    run(["create", "--title", "Block from verified", "--creator", "alpha", "--requires-validation"], db)
    run(["claim", "1", "--agent", "alpha"], db)
    run(["transition", "1", "--to", "in_progress", "--agent", "alpha"], db)
    run(["transition", "1", "--to", "review", "--agent", "alpha"], db)
    run(["transition", "1", "--to", "verified", "--agent", "reviewer"], db)

    t = run(["transition", "1", "--to", "blocked", "--agent", "alpha", "--reason", "waiting on infra"], db)
    check("verified → blocked", t["state"] == "blocked")

    t = run(["claim", "1", "--agent", "alpha"], db)
    check("blocked → claimed", t["state"] == "claimed")


def test_error_cases(db: str):
    """Test various error conditions."""
    print("\n== Error Cases ==")

    # Get nonexistent ticket
    output = run(["get", "999"], db, expect_fail=True)
    check("not found error", "not_found" in output.lower() or "not found" in output.lower())

    # Self-dependency
    run(["create", "--title", "Self dep", "--creator", "alpha"], db)
    output = run(["depend", "1", "--depends-on", "1"], db, expect_fail=True)
    check("self dependency rejected", "self" in output.lower())

    # Double claim
    run(["claim", "1", "--agent", "alpha"], db)
    output = run(["claim", "1", "--agent", "beta"], db, expect_fail=True)
    check("double claim rejected", "already" in output.lower() or "invalid" in output.lower())


def main():
    print("=" * 60)
    print("AIBuddy Integration Test Harness")
    print("=" * 60)
    print(f"Binary: {BINARY}")

    # Each test gets its own temporary database
    test_functions = [
        test_basic_lifecycle,
        test_list_and_filter,
        test_release,
        test_dependencies,
        test_failure_and_reopen,
        test_no_ownership_enforcement,
        test_parent_child,
        test_depth_limit,
        test_tags,
        test_links,
        test_assignee,
        test_comments,
        test_artifacts,
        test_context,
        test_blocked_state,
        test_invalid_transitions,
        test_update_ticket,
        test_delete_ticket,
        test_multi_agent_workflow,
        test_validation_workflow,
        test_rejection_flow,
        test_no_validation_skip_to_done,
        test_criterion_marking,
        test_verified_blocked,
        test_error_cases,
    ]

    for test_fn in test_functions:
        with tempfile.NamedTemporaryFile(suffix=".db", delete=True) as tmp:
            db_path = tmp.name
        try:
            test_fn(db_path)
        except Exception as e:
            global failed
            failed += 1
            errors.append(f"{test_fn.__name__}: {e}")
            print(f"  ERROR: {test_fn.__name__} raised: {e}")
        finally:
            # Clean up
            for ext in ["", "-wal", "-shm"]:
                try:
                    os.unlink(db_path + ext)
                except FileNotFoundError:
                    pass

    print("\n" + "=" * 60)
    print(f"Results: {passed} passed, {failed} failed")
    if errors:
        print("\nFailed tests:")
        for e in errors:
            print(f"  - {e}")
    print("=" * 60)

    sys.exit(0 if failed == 0 else 1)


if __name__ == "__main__":
    main()
