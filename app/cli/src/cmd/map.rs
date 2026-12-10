use anyhow::Context as _;
use mkcursor::{
    project::Project,
    roles::{self, Row},
};

use super::build::BuildTarget;
use crate::Context;

#[derive(clap::Args, Clone)]
pub struct Args {
    #[arg(short, long, help = "Targets to show (blank shows all)")]
    target: Vec<BuildTarget>,

    #[arg(long, help = "Also list roles no cursor fills")]
    all: bool,
}

pub fn run(ctx: Context, args: Args) -> anyhow::Result<()> {
    let project = Project::open(ctx.source_path.as_path())
        .with_context(|| format!("opening project in {}", ctx.source_path.display()))?;
    roles::validate(&project)?;

    let targets = match args.target.is_empty() {
        true => BuildTarget::ALL.to_vec(),
        false => args.target,
    };

    for (index, target) in targets.into_iter().enumerate() {
        if index > 0 {
            println!();
        }

        let target = target.export_target();
        println!("{target}");

        let rows: Vec<Row> = roles::plan(&project, target)
            .into_iter()
            .filter(|row| args.all || row.fill.is_some())
            .collect();
        let width = rows.iter().map(|row| row.role.len()).max().unwrap_or(0);
        let cursor_width = rows
            .iter()
            .filter_map(|row| row.fill.as_ref().map(|(cursor, _)| cursor.len()))
            .max()
            .unwrap_or(0);

        for row in rows {
            match row.fill {
                Some((cursor, reason)) => {
                    println!("  {:width$}  {cursor:cursor_width$}  {reason}", row.role)
                }
                None => println!("  {:width$}  -", row.role),
            }
        }
    }

    Ok(())
}
