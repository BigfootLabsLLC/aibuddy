use anyhow::Result;
use clap::Parser;

use aibuddy::cli::{Cli, Command};

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    // Handle help flags first — these don't require a subcommand or database
    if cli.human_help {
        aibuddy::cli::help::print_human_help();
        return Ok(());
    }

    if let Some(ref section) = cli.ai_help {
        let section = if section.is_empty() {
            None
        } else {
            Some(section.as_str())
        };
        aibuddy::cli::help::print_ai_help(section);
        return Ok(());
    }

    if cli.help || cli.command.is_none() {
        aibuddy::cli::help::print_banner();
        return Ok(());
    }

    let command = cli.command.unwrap();

    match &command {
        Command::ServeMcp => {
            let db_path = cli
                .db
                .unwrap_or_else(|| {
                    std::env::var("AIBUDDY_DB").unwrap_or_else(|_| "aibuddy.db".into())
                });
            aibuddy::mcp::serve_mcp(&db_path).await?;
        }
        Command::Serve { port } => {
            let db_path = cli
                .db
                .unwrap_or_else(|| {
                    std::env::var("AIBUDDY_DB").unwrap_or_else(|_| "aibuddy.db".into())
                });
            aibuddy::web::serve_web(&db_path, *port).await?;
        }
        Command::InitAi => {
            print!("{}", aibuddy::cli::commands::ai_instructions_snippet());
        }
        Command::Init { name, no_default } => {
            let pubkey = aibuddy::identity::init_profile(name, !no_default)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "status": "initialized",
                    "agent_name": name,
                    "public_key": pubkey,
                    "db_path": aibuddy::identity::local_db_path()?.display().to_string(),
                }))?
            );
        }
        _ => {
            aibuddy::cli::commands::run(cli.db, cli.profile, command)?;
        }
    }

    Ok(())
}
