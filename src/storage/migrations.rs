pub const SCHEMA_V1: &str = r#"
CREATE TABLE IF NOT EXISTS tickets (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    ticket_type TEXT    NOT NULL DEFAULT 'task',
    priority    TEXT    NOT NULL DEFAULT 'medium',
    state       TEXT    NOT NULL DEFAULT 'open',
    title       TEXT    NOT NULL,
    description TEXT    NOT NULL DEFAULT '',
    creator     TEXT    NOT NULL,
    claimed_by  TEXT,
    assignee    TEXT,
    reopened    INTEGER NOT NULL DEFAULT 0,
    parent_id   INTEGER REFERENCES tickets(id),
    context     TEXT,
    created_at  TEXT    NOT NULL,
    updated_at  TEXT    NOT NULL
);

CREATE TABLE IF NOT EXISTS dependencies (
    ticket_id     INTEGER NOT NULL REFERENCES tickets(id),
    depends_on_id INTEGER NOT NULL REFERENCES tickets(id),
    PRIMARY KEY (ticket_id, depends_on_id),
    CHECK (ticket_id != depends_on_id)
);

CREATE TABLE IF NOT EXISTS ticket_links (
    source_id INTEGER NOT NULL REFERENCES tickets(id),
    target_id INTEGER NOT NULL REFERENCES tickets(id),
    link_type TEXT    NOT NULL,
    PRIMARY KEY (source_id, target_id, link_type),
    CHECK (source_id != target_id)
);

CREATE TABLE IF NOT EXISTS history (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    ticket_id  INTEGER NOT NULL REFERENCES tickets(id),
    event_type TEXT    NOT NULL,
    agent_id   TEXT,
    from_state TEXT,
    to_state   TEXT,
    reason     TEXT,
    data       TEXT,
    created_at TEXT    NOT NULL
);

CREATE TABLE IF NOT EXISTS ticket_tags (
    ticket_id INTEGER NOT NULL REFERENCES tickets(id),
    tag       TEXT    NOT NULL,
    PRIMARY KEY (ticket_id, tag)
);

CREATE TABLE IF NOT EXISTS comments (
    id        INTEGER PRIMARY KEY AUTOINCREMENT,
    ticket_id INTEGER NOT NULL REFERENCES tickets(id),
    agent_id  TEXT    NOT NULL,
    content   TEXT    NOT NULL,
    created_at TEXT   NOT NULL
);

CREATE TABLE IF NOT EXISTS artifacts (
    id        INTEGER PRIMARY KEY AUTOINCREMENT,
    ticket_id INTEGER NOT NULL REFERENCES tickets(id),
    kind      TEXT    NOT NULL,
    content   TEXT    NOT NULL,
    agent_id  TEXT    NOT NULL,
    created_at TEXT   NOT NULL
);
"#;

pub const SCHEMA_V2: &str = r#"
CREATE TABLE IF NOT EXISTS projects (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    name        TEXT    NOT NULL UNIQUE,
    description TEXT    NOT NULL DEFAULT '',
    parent_id   INTEGER REFERENCES projects(id),
    created_at  TEXT    NOT NULL,
    updated_at  TEXT    NOT NULL
);

-- Add project_id column to tickets if it doesn't exist
-- SQLite doesn't support IF NOT EXISTS for ALTER TABLE, so we check first
"#;

pub const ADD_PROJECT_ID_COLUMN: &str =
    "ALTER TABLE tickets ADD COLUMN project_id INTEGER REFERENCES projects(id)";

pub const INSERT_DEFAULT_PROJECT: &str =
    "INSERT OR IGNORE INTO projects (id, name, description, created_at, updated_at) VALUES (1, 'default', 'Default project', datetime('now'), datetime('now'))";

pub const ADD_REQUIRES_VALIDATION_COLUMN: &str =
    "ALTER TABLE tickets ADD COLUMN requires_validation INTEGER NOT NULL DEFAULT 0";

pub const ADD_VERIFIED_BY_COLUMN: &str =
    "ALTER TABLE tickets ADD COLUMN verified_by TEXT";
