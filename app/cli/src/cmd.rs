use crate::Context;

mod build;
mod init;
mod map;

#[derive(clap::Subcommand, Clone)]
pub enum Command {
    #[command(about = "Create a new mkcursor project")]
    Init(init::Args),

    #[command(about = "Build cursor packs")]
    Build(build::Args),

    #[command(about = "Show which cursor fills each platform role, and why")]
    Map(map::Args),
}

pub fn run(ctx: Context, command: Command) -> anyhow::Result<()> {
    match command {
        Command::Init(args) => init::run(ctx, args),
        Command::Build(args) => build::run(ctx, args),
        Command::Map(args) => map::run(ctx, args),
    }
}
