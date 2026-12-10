use std::path::PathBuf;

use anyhow::Context as _;
use mkcursor::{import, io::DirectoryStore};

use crate::Context;

#[derive(clap::Args, Clone)]
pub struct Args {
    #[arg(
        help = "The pack to import: an Xcursor theme folder, or a folder with a Windows scheme's .inf file"
    )]
    path: PathBuf,

    #[arg(long, help = "Folder to write the new project into")]
    into: PathBuf,
}

pub fn run(_ctx: Context, args: Args) -> anyhow::Result<()> {
    let fallback_name = args
        .path
        .canonicalize()
        .with_context(|| format!("reading {}", args.path.display()))?
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();

    let imported = import::import(
        &DirectoryStore::new(&args.path),
        &fallback_name,
        &mut DirectoryStore::new(&args.into),
    )
    .with_context(|| format!("importing {}", args.path.display()))?;

    for warning in &imported.warnings {
        eprintln!("  warning: {warning}");
    }
    println!(
        "Imported the {} pack \"{}\" into {}",
        imported.target,
        imported.name,
        args.into.display()
    );
    println!(
        "Run `mkcursor --project {} map` to see its roles, or `build` to build it.",
        args.into.display()
    );
    Ok(())
}
