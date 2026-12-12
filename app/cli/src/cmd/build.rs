use std::{collections::BTreeSet, path::PathBuf};

use anyhow::Context as _;
use mkcursor::{export::Build, io::DirectoryStore, project::Project, target::Target};

use super::target_parser;
use crate::Context;

#[derive(clap::Args, Clone)]
pub struct Args {
    #[arg(
        short,
        long,
        help = "Output directory (overrides `build.output`; defaults to <project>/output)"
    )]
    output: Option<PathBuf>,

    #[arg(
        short,
        long,
        value_parser = target_parser(),
        help = "Targets to build (overrides `build.targets`; defaults to all)"
    )]
    target: Vec<Target>,
}

pub fn run(ctx: Context, args: Args) -> anyhow::Result<()> {
    let project = Project::open(ctx.source_path.as_path())
        .with_context(|| format!("opening project in {}", ctx.source_path.display()))?;

    // Options given on the command line win over the project's `[build]`.
    let output = args
        .output
        .unwrap_or_else(|| ctx.source_path.join(&project.build.output));
    let targets: BTreeSet<Target> = if args.target.is_empty() {
        project.build.targets.iter().copied().collect()
    } else {
        args.target.into_iter().collect()
    };

    let build = Build::new(&project)?;

    for target in targets {
        let directory = output.join(target.key());
        println!("Building for {target} -> {}", directory.display());

        let warnings = build
            .export(target, &mut DirectoryStore::new(&directory))
            .with_context(|| format!("building for {target}"))?;

        for warning in warnings {
            eprintln!("  warning: {warning}");
        }
    }

    Ok(())
}
