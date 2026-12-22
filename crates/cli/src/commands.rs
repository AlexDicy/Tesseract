use std::fs::DirBuilder;
use std::io;
use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use tesseract_core::{
    Draft, Membership, Record, RecordId, Role, Storage, Tesseract, User, WorkspaceAccess,
};
use tesseract_models::EmbeddingGemma;
use tesseract_storage::{PostgresStorage, SqliteStorage};

use crate::arguments::{Arguments, Command, Settings, UserCommand, WorkspaceCommand};

pub async fn run(Arguments { settings, command }: Arguments) -> Result<()> {
    let tesseract = open(&settings).await?;
    match command {
        Command::Save { text, context } => {
            let access = workspace(&tesseract, &settings).await?;
            let record =
                tesseract.save(&access, RecordId::generate(), Draft { text, context }).await?;
            println!("Saved {}", record.id);
        }
        Command::Search { question, limit } => {
            let access = workspace(&tesseract, &settings).await?;
            for hit in tesseract.search(&access, &question, limit).await? {
                print_record(&hit.record);
            }
        }
        Command::List { limit } => {
            let access = workspace(&tesseract, &settings).await?;
            for record in tesseract.recent(&access, limit).await? {
                print_record(&record);
            }
        }
        Command::Edit { id, text, context } => {
            let access = workspace(&tesseract, &settings).await?;
            tesseract.update(&access, id, Draft { text, context }).await?;
            println!("Changed {id}");
        }
        Command::Delete { id } => {
            let access = workspace(&tesseract, &settings).await?;
            tesseract.delete(&access, id).await?;
            println!("Deleted {id}");
        }
        Command::Reindex => {
            println!("Updated {} notes", tesseract.refresh_embeddings().await?);
        }
        Command::User(UserCommand::Add { name }) => {
            let user = tesseract.create_user(&name).await?;
            println!("Added {}", user.name);
        }
        Command::Workspace(WorkspaceCommand::Add { name }) => {
            let user = user(&tesseract, &settings).await?;
            let workspace = tesseract.create_workspace(&user, &name).await?;
            println!("Added {} ({})", workspace.name, workspace.id);
        }
        Command::Workspace(WorkspaceCommand::List) => {
            let user = user(&tesseract, &settings).await?;
            for Membership { workspace, role } in tesseract.workspaces(&user).await? {
                println!("{}  {} ({})", workspace.id, workspace.name, describe(role));
            }
        }
        Command::Workspace(WorkspaceCommand::Share { with, role }) => {
            let access = workspace(&tesseract, &settings).await?;
            let with = tesseract.user_by_name(&with).await?;
            tesseract.share_workspace(&access, &with, role.into()).await?;
            println!("Shared {} with {}", access.workspace().name, with.name);
        }
    }
    Ok(())
}

async fn open(settings: &Settings) -> Result<Tesseract> {
    create_private_dir(&settings.data_dir)
        .with_context(|| format!("could not create {}", settings.data_dir.display()))?;
    let storage: Arc<dyn Storage> = match &settings.database_url {
        Some(url) => Arc::new(PostgresStorage::connect(url).await?),
        None => Arc::new(SqliteStorage::open(&settings.data_dir.join("tesseract.db")).await?),
    };
    let embedder = EmbeddingGemma::new(tesseract_models::Settings {
        directory: settings.data_dir.join("models"),
        onnx_runtime: settings.onnx_runtime.clone(),
        threads: settings.threads,
    });
    Ok(Tesseract::new(storage, Arc::new(embedder)))
}

/// Other accounts on the machine cannot look inside.
fn create_private_dir(path: &Path) -> io::Result<()> {
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(path)
}

async fn user(tesseract: &Tesseract, settings: &Settings) -> Result<User> {
    let name = settings.user.as_deref().context("say who you are with --user or TESSERACT_USER")?;
    Ok(tesseract.user_by_name(name).await?)
}

async fn workspace(tesseract: &Tesseract, settings: &Settings) -> Result<WorkspaceAccess> {
    let user = user(tesseract, settings).await?;
    let mut workspaces = tesseract.workspaces(&user).await?;
    if let Some(wanted) = &settings.workspace {
        workspaces.retain(|Membership { workspace, .. }| {
            workspace.name == *wanted || workspace.id.to_string() == *wanted
        });
    }
    match workspaces.as_slice() {
        [membership] => Ok(tesseract.open_workspace(&user, membership.workspace.id).await?),
        [] => bail!("workspace not found"),
        _ => bail!(
            "more than one workspace fits; choose one with --workspace and an id from \
             `tesseract workspace list`"
        ),
    }
}

fn print_record(record: &Record) {
    println!("{}  {}  {}", record.id, record.created_at.date(), record.text);
    if let Some(context) = &record.context {
        println!("    {context}");
    }
}

fn describe(role: Role) -> &'static str {
    match role {
        Role::Reader => "reader",
        Role::Editor => "editor",
        Role::Owner => "owner",
    }
}
