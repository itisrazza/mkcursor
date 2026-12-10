use std::path::PathBuf;

use clap::Parser;

use crate::cmd::Command;

mod cmd;

#[derive(clap::Parser)]
#[command(name = "mkcursor")]
struct Cli {
    #[command(subcommand)]
    command: Command,

    #[arg(short = 'p', long, help = "Path to your project")]
    project: Option<PathBuf>,
}

struct Context {
    source_path: PathBuf,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let (ctx, command) = build_context(cli)?;
    cmd::run(ctx, command)
}

fn build_context(cli: Cli) -> anyhow::Result<(Context, Command)> {
    let source_path = cli.project.unwrap_or(std::env::current_dir()?);

    Ok((Context { source_path }, cli.command))
}
