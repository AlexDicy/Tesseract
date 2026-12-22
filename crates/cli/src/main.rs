mod arguments;
mod commands;
mod open;
mod server;

use anyhow::Result;
use clap::Parser;

use crate::arguments::Arguments;

fn main() -> Result<()> {
    disable_onnx_runtime_telemetry();
    run()
}

#[tokio::main]
async fn run() -> Result<()> {
    commands::run(Arguments::parse()).await
}

/// ONNX Runtime reports its use to Microsoft unless it finds this variable when it starts. Its
/// other switch comes too late to stop the first report.
#[allow(unsafe_code)]
fn disable_onnx_runtime_telemetry() {
    // SAFETY: there are no other threads yet that could read the environment.
    unsafe { std::env::set_var("ORT_DISABLE_TELEMETRY", "1") };
}
