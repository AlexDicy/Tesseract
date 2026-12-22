use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};
use tesseract_core::{RecordId, Role};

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
    /// Folder for the SQLite database and the model
    #[arg(long, env = "TESSERACT_DATA_DIR", default_value = "data", global = true)]
    pub data_dir: PathBuf,
    /// A PostgreSQL database with pgvector, instead of SQLite in the data folder
    #[arg(long, env = "TESSERACT_DATABASE_URL", hide_env_values = true, global = true)]
    pub database_url: Option<String>,
    /// The ONNX Runtime library
    #[arg(long, env = "ORT_DYLIB_PATH", default_value = "libonnxruntime.so", global = true)]
    pub onnx_runtime: PathBuf,
    /// CPU cores to use for the model
    #[arg(long, env = "TESSERACT_THREADS", default_value_t = 2, global = true)]
    pub threads: usize,
    /// Name of the user
    #[arg(long, short, env = "TESSERACT_USER", global = true)]
    pub user: Option<String>,
    /// Name or id of the workspace, if the user has more than one
    #[arg(long, short, env = "TESSERACT_WORKSPACE", global = true)]
    pub workspace: Option<String>,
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
    /// Delete a note
    Delete { id: RecordId },
    /// Prepare all notes for a new embedding model
    Reindex,
    /// Manage users
    #[command(subcommand)]
    User(UserCommand),
    /// Manage workspaces
    #[command(subcommand)]
    Workspace(WorkspaceCommand),
}

#[derive(Subcommand)]
pub enum UserCommand {
    /// Add a user with a workspace of their own
    Add { name: String },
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
