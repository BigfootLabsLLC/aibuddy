use chrono::{DateTime, Utc};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TicketState {
    Open,
    Claimed,
    InProgress,
    Review,
    Verified,
    Blocked,
    Done,
    Failed,
}

impl TicketState {
    pub fn as_str(&self) -> &'static str {
        match self {
            TicketState::Open => "open",
            TicketState::Claimed => "claimed",
            TicketState::InProgress => "in_progress",
            TicketState::Review => "review",
            TicketState::Verified => "verified",
            TicketState::Blocked => "blocked",
            TicketState::Done => "done",
            TicketState::Failed => "failed",
        }
    }

    pub fn is_terminal(&self) -> bool {
        matches!(self, TicketState::Done | TicketState::Failed)
    }
}

impl std::fmt::Display for TicketState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for TicketState {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "open" => Ok(TicketState::Open),
            "claimed" => Ok(TicketState::Claimed),
            "in_progress" => Ok(TicketState::InProgress),
            "review" => Ok(TicketState::Review),
            "verified" => Ok(TicketState::Verified),
            "blocked" => Ok(TicketState::Blocked),
            "done" => Ok(TicketState::Done),
            "failed" => Ok(TicketState::Failed),
            _ => Err(format!("unknown state: {s}")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    Low,
    Medium,
    High,
    Critical,
}

impl std::fmt::Display for Priority {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Priority::Low => f.write_str("low"),
            Priority::Medium => f.write_str("medium"),
            Priority::High => f.write_str("high"),
            Priority::Critical => f.write_str("critical"),
        }
    }
}

impl std::str::FromStr for Priority {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "low" => Ok(Priority::Low),
            "medium" => Ok(Priority::Medium),
            "high" => Ok(Priority::High),
            "critical" => Ok(Priority::Critical),
            _ => Err(format!("unknown priority: {s}")),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, JsonSchema)]
pub struct TicketContext {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub code_refs: Vec<CodeRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment: Option<Environment>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub acceptance_criteria: Vec<AcceptanceCriterion>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prior_attempts: Vec<PriorAttempt>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub input_artifacts: Vec<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CodeRef {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Environment {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub working_dir: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct AcceptanceCriterion {
    pub criterion: String,
    #[serde(default)]
    pub checkable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check_command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub met: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct PriorAttempt {
    pub agent: String,
    pub summary: String,
    pub outcome: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_ids: Option<Vec<i64>>,
}

impl TicketContext {
    /// Merge new context into existing, enforcing append-only semantics.
    /// Arrays are extended. Environment can only be set if currently None.
    /// Custom keys are merged (new keys added, existing keys preserved).
    pub fn merge(&mut self, other: TicketContext) -> Result<(), String> {
        self.code_refs.extend(other.code_refs);
        self.acceptance_criteria.extend(other.acceptance_criteria);
        self.prior_attempts.extend(other.prior_attempts);
        self.input_artifacts.extend(other.input_artifacts);

        if let Some(new_env) = other.environment {
            if self.environment.is_some() {
                return Err("environment is already set and cannot be overwritten".into());
            }
            self.environment = Some(new_env);
        }

        if let Some(new_custom) = other.custom {
            match (&mut self.custom, new_custom) {
                (Some(existing), serde_json::Value::Object(new_map)) => {
                    if let serde_json::Value::Object(ref mut existing_map) = existing {
                        for (k, v) in new_map {
                            if !existing_map.contains_key(&k) {
                                existing_map.insert(k, v);
                            }
                        }
                    }
                }
                (None, new_val) => {
                    self.custom = Some(new_val);
                }
                _ => {}
            }
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ticket {
    pub id: i64,
    pub ticket_type: String,
    pub priority: Priority,
    pub state: TicketState,
    pub title: String,
    pub description: String,
    pub creator: String,
    pub claimed_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assignee: Option<String>,
    pub reopened: bool,
    pub requires_validation: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verified_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<TicketContext>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct NewTicket {
    pub title: String,
    pub description: Option<String>,
    pub ticket_type: Option<String>,
    pub priority: Option<Priority>,
    pub creator: String,
    pub assignee: Option<String>,
    pub parent_id: Option<i64>,
    pub project_id: Option<i64>,
    #[serde(default)]
    pub requires_validation: bool,
    pub context: Option<TicketContext>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct TicketLink {
    pub source_id: i64,
    pub target_id: i64,
    pub link_type: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct TicketFilter {
    pub state: Option<TicketState>,
    pub priority: Option<Priority>,
    pub claimed_by: Option<String>,
    pub assignee: Option<String>,
    pub creator: Option<String>,
    pub tag: Option<String>,
    pub project_id: Option<i64>,
}
