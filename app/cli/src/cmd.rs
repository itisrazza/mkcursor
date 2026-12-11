use clap::builder::{PossibleValue, PossibleValuesParser, TypedValueParser};
use mkcursor::target::Target;

use crate::Context;

mod build;
mod import;
mod init;
mod map;

#[derive(clap::Subcommand, Clone)]
pub enum Command {
    #[command(about = "Create a new mkcursor project")]
    Init(init::Args),

    #[command(about = "Build cursor packs")]
    Build(build::Args),

    #[command(about = "Show which cursor fills each target role, and why")]
    Map(map::Args),

    #[command(about = "Turn an existing cursor pack into a new project")]
    Import(import::Args),
}

pub fn run(ctx: Context, command: Command) -> anyhow::Result<()> {
    match command {
        Command::Init(args) => init::run(ctx, args),
        Command::Build(args) => build::run(ctx, args),
        Command::Map(args) => map::run(ctx, args),
        Command::Import(args) => import::run(ctx, args),
    }
}

/// Accepts each target's key, and its aliases without listing them.
fn target_parser() -> impl TypedValueParser<Value = Target> {
    PossibleValuesParser::new(Target::ALL.iter().map(|target| {
        PossibleValue::new(target.key())
            .aliases(target.aliases().iter().copied())
            .help(target.description())
    }))
    .try_map(|name| name.parse::<Target>())
}
