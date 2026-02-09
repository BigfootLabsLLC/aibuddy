use std::path::PathBuf;

use anyhow::{Context, Result};
use ed25519_dalek::SigningKey;
use rand::rngs::OsRng;
use rusqlite::Connection;

/// Returns the path to the local identity database.
/// `~/.config/aibuddy/aibuddy-local.db`
pub fn local_db_path() -> Result<PathBuf> {
    let config_dir = dirs::config_dir()
        .context("Could not determine config directory")?
        .join("aibuddy");
    Ok(config_dir.join("aibuddy-local.db"))
}

/// Open (or create) the local identity database and ensure schema exists.
pub fn open_local_db() -> Result<Connection> {
    let db_path = local_db_path()?;

    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("Failed to create config directory: {}", parent.display()))?;
    }

    let conn = Connection::open(&db_path)
        .with_context(|| format!("Failed to open identity database: {}", db_path.display()))?;

    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS profiles (
            name TEXT PRIMARY KEY,
            public_key TEXT NOT NULL,
            private_key_pem TEXT NOT NULL,
            is_default INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        );"
    )?;

    Ok(conn)
}

/// Initialize a new agent profile with a generated ed25519 keypair.
/// Returns the public key fingerprint (hex-encoded).
pub fn init_profile(name: &str, set_default: bool) -> Result<String> {
    let conn = open_local_db()?;

    // Check if profile already exists
    let exists: bool = conn.query_row(
        "SELECT COUNT(*) > 0 FROM profiles WHERE name = ?1",
        [name],
        |row| row.get(0),
    )?;

    if exists {
        anyhow::bail!("Profile '{}' already exists. Use a different name or delete the existing profile.", name);
    }

    // Generate ed25519 keypair
    let signing_key = SigningKey::generate(&mut OsRng);
    let verifying_key = signing_key.verifying_key();

    // Encode keys
    let public_key_hex = hex_encode(verifying_key.as_bytes());
    let private_key_pem = pem_encode_private(&signing_key);

    // If setting as default, clear existing defaults
    if set_default {
        conn.execute("UPDATE profiles SET is_default = 0", [])?;
    }

    conn.execute(
        "INSERT INTO profiles (name, public_key, private_key_pem, is_default) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![name, public_key_hex, private_key_pem, set_default as i32],
    )?;

    Ok(public_key_hex)
}

/// Get the agent name for the default profile, if one exists.
pub fn get_default_agent() -> Result<Option<String>> {
    let db_path = local_db_path()?;
    if !db_path.exists() {
        return Ok(None);
    }

    let conn = Connection::open(&db_path)?;

    // Check if profiles table exists
    let table_exists: bool = conn.query_row(
        "SELECT COUNT(*) > 0 FROM sqlite_master WHERE type='table' AND name='profiles'",
        [],
        |row| row.get(0),
    )?;

    if !table_exists {
        return Ok(None);
    }

    let result = conn.query_row(
        "SELECT name FROM profiles WHERE is_default = 1 LIMIT 1",
        [],
        |row| row.get::<_, String>(0),
    );

    match result {
        Ok(name) => Ok(Some(name)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Get the agent name for a specific profile.
pub fn get_profile_agent(profile: &str) -> Result<Option<String>> {
    let db_path = local_db_path()?;
    if !db_path.exists() {
        return Ok(None);
    }

    let conn = Connection::open(&db_path)?;

    let result = conn.query_row(
        "SELECT name FROM profiles WHERE name = ?1",
        [profile],
        |row| row.get::<_, String>(0),
    );

    match result {
        Ok(name) => Ok(Some(name)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// List all profiles.
pub fn list_profiles() -> Result<Vec<ProfileInfo>> {
    let conn = open_local_db()?;

    let mut stmt = conn.prepare(
        "SELECT name, public_key, is_default, created_at FROM profiles ORDER BY created_at"
    )?;

    let profiles = stmt.query_map([], |row| {
        Ok(ProfileInfo {
            name: row.get(0)?,
            public_key: row.get(1)?,
            is_default: row.get::<_, i32>(2)? != 0,
            created_at: row.get(3)?,
        })
    })?
    .collect::<Result<Vec<_>, _>>()?;

    Ok(profiles)
}

#[derive(Debug)]
pub struct ProfileInfo {
    pub name: String,
    pub public_key: String,
    pub is_default: bool,
    pub created_at: String,
}

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

/// Resolve the agent identity from multiple sources:
/// 1. Explicit value (from --agent or --creator flag)
/// 2. AIBUDDY_AGENT env var
/// 3. Profile (from --profile flag or AIBUDDY_PROFILE env var)
/// 4. Default profile in local identity DB
/// 5. Error with instructions to run init
pub fn resolve_agent(explicit: Option<&str>) -> Result<String> {
    resolve_agent_with_profile(explicit, None)
}

/// Resolve agent identity with an optional profile override.
pub fn resolve_agent_with_profile(explicit: Option<&str>, profile: Option<&str>) -> Result<String> {
    // 1. Explicit flag
    if let Some(name) = explicit {
        return Ok(name.to_string());
    }

    // 2. Environment variable
    if let Ok(name) = std::env::var("AIBUDDY_AGENT") {
        if !name.is_empty() {
            return Ok(name);
        }
    }

    // 3. Profile (flag or env var)
    let profile = profile
        .map(|s| s.to_string())
        .or_else(|| std::env::var("AIBUDDY_PROFILE").ok().filter(|s| !s.is_empty()));

    if let Some(profile_name) = &profile {
        if let Some(name) = get_profile_agent(profile_name)? {
            return Ok(name);
        }
        anyhow::bail!(
            "Profile '{}' not found.\n\n\
            To create it, run: aibuddy init --name <agent-name> --profile {}\n\
            To see available profiles, run: aibuddy init --name <name> (creates a new one)",
            profile_name, profile_name
        );
    }

    // 4. Default profile in local DB
    if let Some(name) = get_default_agent()? {
        return Ok(name);
    }

    // 5. Error with AI-friendly instructions
    anyhow::bail!(
        "No agent identity configured.\n\n\
        To fix this, run: aibuddy init --name <your-agent-name>\n\n\
        This creates a persistent identity so you don't need --agent on every command.\n\
        Alternatively, pass --agent <name> or set the AIBUDDY_AGENT environment variable."
    );
}

fn pem_encode_private(key: &SigningKey) -> String {
    use ed25519_dalek::pkcs8::EncodePrivateKey;
    // Use PKCS8 PEM encoding
    key.to_pkcs8_pem(ed25519_dalek::pkcs8::spki::der::pem::LineEnding::LF)
        .expect("Failed to encode private key as PEM")
        .to_string()
}
