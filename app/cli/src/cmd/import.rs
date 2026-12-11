use std::path::PathBuf;

use anyhow::Context as _;
use mkcursor::{
    import,
    io::{DirectoryStore, MemoryStore, ProjectStore},
};

use crate::Context;

#[derive(clap::Args, Clone)]
pub struct Args {
    #[arg(
        help = "The pack to import: an Xcursor theme folder, a folder with a Windows scheme's .inf file, or a MaCursor .cursor file"
    )]
    path: PathBuf,

    #[arg(long, help = "Folder to write the new project into")]
    into: PathBuf,
}

pub fn run(_ctx: Context, args: Args) -> anyhow::Result<()> {
    let path = args
        .path
        .canonicalize()
        .with_context(|| format!("reading {}", args.path.display()))?;
    let fallback_name = path
        .file_stem()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();

    // A single file, such as a MaCursor theme, is imported on its own.
    let source: Box<dyn ProjectStore> = match path.is_file() {
        true => {
            let mut store = MemoryStore::new();
            let data =
                std::fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
            store.put(path.file_name().unwrap_or_default().as_ref(), &data)?;
            Box::new(store)
        }
        false => Box::new(DirectoryStore::new(&path)),
    };

    let imported = import::import(
        source.as_ref(),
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
