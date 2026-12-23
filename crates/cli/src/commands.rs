use anyhow::{Context, Result, bail};
use tesseract_core::{
    Draft, Membership, Places, Record, RecordId, Role, Stock, Tesseract, User, Workspace,
    WorkspaceAccess, WorkspaceId,
};
use tesseract_server::WebAddress;
use tesseract_storage::PostgresStorage;
use time::OffsetDateTime;

use crate::arguments::{Arguments, Command, Settings, UserCommand, WorkspaceCommand};
use crate::open::{Opened, open_sqlite, secret, sqlite_path};
use crate::server;

pub async fn run(Arguments { settings, command }: Arguments) -> Result<()> {
    let command = match command {
        Command::Serve(arguments) => return server::serve(&settings, arguments).await,
        Command::Health { listen } => return server::check_health(listen),
        Command::CopyToPostgres => return copy_to_postgres(&settings).await,
        command => command,
    };
    let opened = Opened::new(&settings).await?;
    let tesseract = &opened.tesseract;
    match command {
        Command::Serve(_) | Command::Health { .. } | Command::CopyToPostgres => {
            unreachable!("handled above")
        }
        Command::Backup(arguments) => {
            let backups =
                opened.backups(&arguments).context("back up PostgreSQL with its own tools")?;
            println!("Saved {}", backups.create(OffsetDateTime::now_utc()).await?.display());
        }
        Command::Save { text, context } => {
            let access = workspace(tesseract, &settings).await?;
            let record = tesseract.save(&access, RecordId::generate(), note(text, context)).await?;
            println!("Saved {}", record.id);
        }
        Command::Search { question, limit } => {
            let accesses = workspaces(tesseract, &settings).await?;
            for hit in tesseract.search(&accesses, &question, limit).await? {
                let access = access_to(&accesses, &hit.record)?;
                print_record(&hit.record, &tesseract.places(access).await?);
                if accesses.len() > 1 {
                    println!("    Workspace: {}", access.workspace().name);
                }
            }
        }
        Command::List { limit } => {
            let access = workspace(tesseract, &settings).await?;
            let places = tesseract.places(&access).await?;
            for record in tesseract.recent(&access, None, None, limit).await? {
                print_record(&record, &places);
            }
        }
        Command::Edit { id, text, context } => {
            let accesses = workspaces(tesseract, &settings).await?;
            let (access, record) = tesseract.locate(&accesses, id).await?;
            // Items keep what the command line cannot change.
            let draft = Draft { text, context, stock: record.stock, photos: record.photos };
            tesseract.update(access, id, draft).await?;
            println!("Changed {id}");
        }
        Command::Move { id, to } => {
            let user = user(tesseract, &settings).await?;
            let accesses = tesseract.open_workspaces(&user).await?;
            let (from, _) = tesseract.locate(&accesses, id).await?;
            let to = only_one(named(accesses.clone(), &to))?;
            tesseract.move_record(from, &to, id).await?;
            println!("Moved {id} to {}", to.workspace().name);
        }
        Command::Delete { id } => {
            let accesses = workspaces(tesseract, &settings).await?;
            let (access, _) = tesseract.locate(&accesses, id).await?;
            tesseract.delete(access, id).await?;
            println!("Deleted {id}. `tesseract restore` brings it back for 30 days");
        }
        Command::Trash { limit } => {
            let accesses = workspaces(tesseract, &settings).await?;
            for trashed in tesseract.trash(&accesses, None, limit).await? {
                let access = access_to(&accesses, &trashed.record)?;
                print_record(&trashed.record, &tesseract.places(access).await?);
                println!("    Restorable until {}", trashed.expires_at().date());
            }
        }
        Command::Restore { id } => {
            let accesses = workspaces(tesseract, &settings).await?;
            let trash = tesseract.trash(&accesses, None, u32::MAX).await?;
            let trashed = trash.iter().find(|trashed| trashed.record.id == id);
            let trashed = trashed.context("this is not in the trash")?;
            tesseract.restore(access_to(&accesses, &trashed.record)?, id).await?;
            println!("Restored {id}");
        }
        Command::Reindex => {
            println!("Updated {} notes", tesseract.refresh_embeddings().await?);
        }
        Command::User(UserCommand::Add { name }) => {
            let user = tesseract.create_user(&name).await?;
            println!("Added {}", user.name);
            match &settings.web_address {
                Some(address) => invite(tesseract, &user, address).await?,
                None => println!("Set TESSERACT_WEB_ADDRESS to get a link for signing in"),
            }
        }
        Command::User(UserCommand::Invite { name }) => {
            let address = settings.web_address.as_ref().context("set TESSERACT_WEB_ADDRESS")?;
            invite(tesseract, &tesseract.user_by_name(&name).await?, address).await?;
        }
        Command::User(UserCommand::List) => {
            for person in tesseract.people().await? {
                let role = if person.is_administrator { " (administrator)" } else { "" };
                println!("{}{role}", person.user.name);
            }
        }
        Command::User(UserCommand::Promote { name }) => {
            let user = tesseract.user_by_name(&name).await?;
            tesseract.set_administrator(&user, true).await?;
            println!("{} is now an administrator", user.name);
        }
        Command::User(UserCommand::Demote { name }) => {
            let user = tesseract.user_by_name(&name).await?;
            tesseract.set_administrator(&user, false).await?;
            println!("{} is no longer an administrator", user.name);
        }
        Command::Workspace(WorkspaceCommand::Add { name }) => {
            let user = user(tesseract, &settings).await?;
            let id = WorkspaceId::generate();
            let Membership { workspace, .. } = tesseract.create_workspace(&user, id, &name).await?;
            println!("Added {} ({})", workspace.name, workspace.id);
        }
        Command::Workspace(WorkspaceCommand::List) => {
            let user = user(tesseract, &settings).await?;
            for Membership { workspace, role } in tesseract.workspaces(&user).await? {
                println!("{}  {} ({})", workspace.id, workspace.name, describe(role));
            }
        }
        Command::Workspace(WorkspaceCommand::Share { with, role }) => {
            let access = workspace(tesseract, &settings).await?;
            let with = tesseract.user_by_name(&with).await?;
            tesseract.share_workspace(&access, &with, role.into()).await?;
            println!("Shared {} with {}", access.workspace().name, with.name);
        }
    }
    Ok(())
}

async fn copy_to_postgres(settings: &Settings) -> Result<()> {
    let url = secret(&settings.database_url, &settings.database_url_file)?
        .context("set TESSERACT_DATABASE_URL to a new PostgreSQL database")?;
    let path = sqlite_path(settings);
    if !path.exists() {
        bail!("there is no SQLite database at {}", path.display());
    }
    let from = open_sqlite(settings).await?;
    let to = PostgresStorage::connect(&url).await?;
    let records = tesseract_storage::copy_to_postgres(&from, &to).await?;
    println!("Copied everything, with {records} notes and items. {} is unchanged", path.display());
    Ok(())
}

async fn invite(tesseract: &Tesseract, user: &User, address: &WebAddress) -> Result<()> {
    let (token, invitation) = tesseract.invite(user).await?;
    println!("{}", address.invitation_link(&token));
    println!("This link works once, until {} UTC", invitation.expires_at.date());
    Ok(())
}

async fn user(tesseract: &Tesseract, settings: &Settings) -> Result<User> {
    let name = settings.user.as_deref().context("say who you are with --user or TESSERACT_USER")?;
    Ok(tesseract.user_by_name(name).await?)
}

async fn workspace(tesseract: &Tesseract, settings: &Settings) -> Result<WorkspaceAccess> {
    only_one(workspaces(tesseract, settings).await?)
}

/// All of the user's workspaces, unless the settings name one.
async fn workspaces(tesseract: &Tesseract, settings: &Settings) -> Result<Vec<WorkspaceAccess>> {
    let user = user(tesseract, settings).await?;
    let accesses = tesseract.open_workspaces(&user).await?;
    let found = match &settings.workspace {
        Some(wanted) => named(accesses, wanted),
        None => accesses,
    };
    if found.is_empty() { bail!("workspace not found") } else { Ok(found) }
}

fn access_to<'a>(accesses: &'a [WorkspaceAccess], record: &Record) -> Result<&'a WorkspaceAccess> {
    let mut accesses = accesses.iter();
    accesses.find(|access| access.workspace().id == record.workspace).context("workspace not found")
}

fn named(mut accesses: Vec<WorkspaceAccess>, wanted: &str) -> Vec<WorkspaceAccess> {
    accesses.retain(|access| {
        let Workspace { id, name } = access.workspace();
        name == wanted || id.to_string() == wanted
    });
    accesses
}

fn only_one(mut accesses: Vec<WorkspaceAccess>) -> Result<WorkspaceAccess> {
    match (accesses.pop(), accesses.is_empty()) {
        (Some(access), true) => Ok(access),
        (None, _) => bail!("workspace not found"),
        _ => bail!(
            "more than one workspace fits; choose one by its id from `tesseract workspace list`"
        ),
    }
}

fn note(text: String, context: Option<String>) -> Draft {
    Draft { text, context, ..Draft::default() }
}

fn print_record(record: &Record, places: &Places) {
    println!("{}  {}  {}", record.id, record.created_at.date(), record.text);
    if let Some(context) = &record.context {
        println!("    {context}");
    }
    for Stock { count, place } in &record.stock {
        let place = place.map_or("unknown place".to_owned(), |id| places.path(id).join(" > "));
        println!("    {count} in {place}");
    }
}

fn describe(role: Role) -> &'static str {
    match role {
        Role::Reader => "reader",
        Role::Editor => "editor",
        Role::Owner => "owner",
    }
}
