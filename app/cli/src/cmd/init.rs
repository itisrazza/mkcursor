use std::path::Path;

use anyhow::{Context as _, bail};
use indexmap::IndexMap;
use mkcursor::{
    core::project::{CursorDef, ProjectFile},
    io::{DirectoryStore, ProjectStore},
    project::PROJECT_FILE,
};

use crate::Context;

#[derive(clap::Args, Clone)]
pub struct Args {
    #[arg(
        short,
        long,
        help = "Name of the cursor pack (defaults to the folder name)"
    )]
    name: Option<String>,

    #[arg(short, long, help = "Author of the cursor pack")]
    author: String,

    #[arg(short, long, help = "Licence of the cursor pack")]
    license: Option<String>,
}

pub fn run(ctx: Context, args: Args) -> anyhow::Result<()> {
    let manifest = ctx.source_path.join(PROJECT_FILE);
    if manifest.exists() {
        bail!("{} already exists", manifest.display());
    }

    let name = match args.name {
        Some(name) => name,
        None => folder_name(&ctx.source_path)?,
    };

    let project = ProjectFile {
        version: ProjectFile::VERSION,
        name,
        author: args.author,
        license: args.license,
        build: None,
        cursors: IndexMap::from([(
            "default".to_string(),
            CursorDef {
                hotspot: Some([0.0, 0.0].into()),
                ..CursorDef::default()
            },
        )]),
    };

    DirectoryStore::new(&ctx.source_path)
        .put(PROJECT_FILE.as_ref(), project.to_toml()?.as_bytes())
        .with_context(|| format!("writing {}", manifest.display()))?;

    println!("Created {}", manifest.display());
    println!("Add default.svg (or default.png) next to it, then run `mkcursor build`.");
    Ok(())
}

fn folder_name(path: &Path) -> anyhow::Result<String> {
    path.canonicalize()?
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .context("can't name the project after its folder; pass --name")
}
