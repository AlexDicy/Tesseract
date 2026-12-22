mod arguments;
mod commands;

use anyhow::Result;
use clap::Parser;

use crate::arguments::Arguments;

#[tokio::main]
async fn main() -> Result<()> {
    commands::run(Arguments::parse()).await
}
