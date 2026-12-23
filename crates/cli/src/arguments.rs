use std::net::SocketAddr;
use std::num::NonZeroUsize;
use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};
use tesseract_core::{RecordId, Role};
use tesseract_models::SearchModel;
use tesseract_server::WebAddress;

/// Save things in plain words, and find them again in plain words
#[derive(Parser)]
#[command(name = "tesseract", version)]
pub struct Arguments {
    #[command(flatten)]
    pub settings: Settings,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Args)]
pub struct Settings {
    /// Folder for the photos, the SQLite database and the models
    #[arg(long, env = "TESSERACT_DATA_DIR", default_value = "data", global = true)]
    pub data_dir: PathBuf,
    /// Folder for copies of the SQLite database. By default "backups" in the data folder
    #[arg(long, env = "TESSERACT_BACKUP_DIR", global = true)]
    pub backup_dir: Option<PathBuf>,
    /// A PostgreSQL database with pgvector, instead of SQLite in the data folder
    #[arg(long, env = "TESSERACT_DATABASE_URL", hide_env_values = true, global = true)]
    pub database_url: Option<String>,
    /// A file with the database URL, such as a Docker secret
    #[arg(long, env = "TESSERACT_DATABASE_URL_FILE", global = true)]
    #[arg(conflicts_with = "database_url")]
    pub database_url_file: Option<PathBuf>,
    /// Where people open Tesseract in a browser, such as https://tesseract.example
    ///
    /// Passkeys only work at the address they were created for.
    #[arg(long, env = "TESSERACT_WEB_ADDRESS", global = true)]
    pub web_address: Option<WebAddress>,
    /// The ONNX Runtime library
    #[arg(long, env = "ORT_DYLIB_PATH", default_value = "libonnxruntime.so", global = true)]
    pub onnx_runtime: PathBuf,
    /// The model that finds notes by their meaning
    ///
    /// After a change, the server calculates new vectors for all notes in the background. Search
    /// uses the old model until they are complete.
    #[arg(long, env = "TESSERACT_SEARCH_MODEL", global = true)]
    #[arg(value_enum, default_value_t = SearchModelName::EmbeddingGemma4Bit)]
    pub search_model: SearchModelName,
    /// Also find notes and items by what is visible in their photos
    ///
    /// The server prepares the photos in the background, also those from before. Once there are
    /// photos, this needs about 420 MB more memory.
    #[arg(long, env = "TESSERACT_PHOTO_SEARCH", global = true)]
    pub photo_search: bool,
    /// CPU cores to use for each model
    #[arg(long, env = "TESSERACT_THREADS", default_value_t = 2, global = true)]
    pub threads: usize,
    /// Name of the user
    #[arg(long, short, env = "TESSERACT_USER", global = true)]
    pub user: Option<String>,
    /// Name or id of the workspace. Needed to save or list if the user has more than one, and
    /// limits a search to it
    #[arg(long, short, env = "TESSERACT_WORKSPACE", global = true)]
    pub workspace: Option<String>,
}

impl Settings {
    pub fn backup_dir(&self) -> PathBuf {
        self.backup_dir.clone().unwrap_or_else(|| self.data_dir.join("backups"))
    }
}

#[derive(Subcommand)]
pub enum Command {
    /// Save a note
    Save {
        text: String,
        /// Extra words that help to find it
        #[arg(long, short)]
        context: Option<String>,
    },
    /// Find notes by meaning
    Search {
        question: String,
        #[arg(long, short, default_value_t = 5)]
        limit: usize,
    },
    /// Show the newest notes
    List {
        #[arg(long, short, default_value_t = 20)]
        limit: u32,
    },
    /// Replace a note
    Edit {
        id: RecordId,
        text: String,
        /// Extra words that help to find it. Without this, the note loses its context
        #[arg(long, short)]
        context: Option<String>,
    },
    /// Move a note or item to another workspace
    Move {
        id: RecordId,
        /// Name or id of the other workspace
        to: String,
    },
    /// Move a note or item to the trash, where it stays for 30 days
    Delete { id: RecordId },
    /// Show what was deleted
    Trash {
        #[arg(long, short, default_value_t = 20)]
        limit: u32,
    },
    /// Bring a note or item back from the trash
    Restore { id: RecordId },
    /// Answer requests from browsers and other programs
    Serve(ServeArguments),
    /// Check that the server on this machine works
    Health {
        /// The address that it listens on
        #[arg(long, env = "TESSERACT_LISTEN", default_value = DEFAULT_LISTEN)]
        listen: SocketAddr,
    },
    /// Copy the SQLite database to the backup folder
    Backup(BackupArguments),
    /// Copy everything from SQLite to the PostgreSQL database that is set, which must be new
    ///
    /// Stop the server first, because the copy misses what is saved later. The photos stay in the
    /// data folder.
    CopyToPostgres,
    /// Change to the search model that is set. The server does this by itself
    Reindex,
    /// Manage users
    #[command(subcommand)]
    User(UserCommand),
    /// Manage workspaces
    #[command(subcommand)]
    Workspace(WorkspaceCommand),
}

const DEFAULT_LISTEN: &str = "127.0.0.1:8080";

#[derive(Args)]
pub struct ServeArguments {
    /// The address to listen on
    #[arg(long, env = "TESSERACT_LISTEN", default_value = DEFAULT_LISTEN)]
    pub listen: SocketAddr,
    #[command(flatten)]
    pub provider: ProviderArguments,
    #[command(flatten)]
    pub backup: BackupArguments,
}

/// To sign in with an account from an OpenID Connect provider, next to passkeys
#[derive(Args)]
pub struct ProviderArguments {
    /// Turns on signing in with a provider
    #[arg(long, env = "TESSERACT_PROVIDER_CLIENT_ID")]
    pub provider_client_id: Option<String>,
    #[arg(long, env = "TESSERACT_PROVIDER_CLIENT_SECRET", hide_env_values = true)]
    pub provider_client_secret: Option<String>,
    /// A file with the client secret, such as a Docker secret
    #[arg(long, env = "TESSERACT_PROVIDER_CLIENT_SECRET_FILE")]
    #[arg(conflicts_with = "provider_client_secret")]
    pub provider_client_secret_file: Option<PathBuf>,
    #[arg(long, env = "TESSERACT_PROVIDER_ISSUER", default_value = "https://accounts.google.com")]
    pub provider_issuer: String,
    /// The name to show to people
    #[arg(long, env = "TESSERACT_PROVIDER_NAME", default_value = "Google")]
    pub provider_name: String,
}

#[derive(Args)]
pub struct BackupArguments {
    /// How many copies to keep. The server makes one a day
    #[arg(long, env = "TESSERACT_BACKUPS_KEPT", default_value = "14")]
    pub backups_kept: NonZeroUsize,
}

#[derive(Subcommand)]
pub enum UserCommand {
    /// Add a user with a workspace of their own
    Add { name: String },
    /// Get a new link for a user who cannot sign in any more
    Invite { name: String },
    /// Show all users
    List,
    /// Let a user add and invite people on the web page. The first user already can
    Promote { name: String },
    /// Take this right back
    Demote { name: String },
}

#[derive(Subcommand)]
pub enum WorkspaceCommand {
    /// Create a workspace
    Add { name: String },
    /// Show your workspaces
    List,
    /// Give someone access to a workspace, or change their role
    Share {
        with: String,
        #[arg(value_enum)]
        role: RoleName,
    },
}

#[derive(Clone, Copy, ValueEnum)]
pub enum SearchModelName {
    /// Needs about 0.3 GB of memory
    #[value(name = "embeddinggemma-300m-q4")]
    EmbeddingGemma4Bit,
    /// Finds a little more, but needs about 1.5 GB of memory and four times as long
    #[value(name = "embeddinggemma-300m-q8")]
    EmbeddingGemma8Bit,
}

impl From<SearchModelName> for SearchModel {
    fn from(name: SearchModelName) -> Self {
        match name {
            SearchModelName::EmbeddingGemma4Bit => Self::EmbeddingGemma4Bit,
            SearchModelName::EmbeddingGemma8Bit => Self::EmbeddingGemma8Bit,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
pub enum RoleName {
    Reader,
    Editor,
    Owner,
}

impl From<RoleName> for Role {
    fn from(name: RoleName) -> Self {
        match name {
            RoleName::Reader => Self::Reader,
            RoleName::Editor => Self::Editor,
            RoleName::Owner => Self::Owner,
        }
    }
}
