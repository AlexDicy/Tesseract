use anyhow::{Context, Result, bail};
use tesseract_core::{
    Draft, Membership, Places, Record, RecordId, Role, Stock, Tesseract, User, WorkspaceAccess,
    WorkspaceId,
};
use tesseract_server::WebAddress;
use time::OffsetDateTime;

use crate::arguments::{Arguments, Command, Settings, UserCommand, WorkspaceCommand};
use crate::open::Opened;
use crate::server;

pub async fn run(Arguments { settings, command }: Arguments) -> Result<()> {
    let command = match command {
        Command::Serve(arguments) => return server::serve(&settings, arguments).await,
        Command::Health { listen } => return server::check_health(listen),
        command => command,
    };
    let opened = Opened::new(&settings).await?;
    let tesseract = &opened.tesseract;
    match command {
        Command::Serve(_) | Command::Health { .. } => unreachable!("handled above"),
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
            let access = workspace(tesseract, &settings).await?;
            let places = tesseract.places(&access).await?;
            for hit in tesseract.search(&access, &question, limit).await? {
                print_record(&hit.record, &places);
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
            let access = workspace(tesseract, &settings).await?;
            let record = tesseract.record(&access, id).await?;
            // Items keep what the command line cannot change.
            let draft = Draft { text, context, stock: record.stock, photos: record.photos };
            tesseract.update(&access, id, draft).await?;
            println!("Changed {id}");
        }
        Command::Delete { id } => {
            let access = workspace(tesseract, &settings).await?;
            tesseract.delete(&access, id).await?;
            println!("Deleted {id}");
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
