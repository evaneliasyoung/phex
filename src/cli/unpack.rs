use std::{io::IsTerminal, path::PathBuf};

use anyhow::Result;
use clap::Args;

#[derive(Debug, Args)]
pub(super) struct UnpackArgs {
    /// Phaser atlas JSON file
    #[arg(value_parser = json_path)]
    atlas: PathBuf,

    /// Output directory
    #[arg(short = 'o', long = "output")]
    output_dir: Option<PathBuf>,

    /// Number of concurrent workers
    #[arg(short = 'w', long, default_value_t = default_workers())]
    workers: usize,

    /// Disable progress bars
    #[arg(long)]
    no_progress: bool,
}

pub(super) fn run(args: UnpackArgs) -> Result<()> {
    let output = args.output_dir.as_deref();
    let show_progress = !args.no_progress && std::io::stdout().is_terminal();
    let summary = crate::unpack::run(&args.atlas, output, args.workers, show_progress)?;
    println!(
        "Extracted {} sprites from {} texture sheets",
        summary.frames, summary.textures
    );
    Ok(())
}

fn default_workers() -> usize {
    std::thread::available_parallelism()
        .map_or(1, usize::from)
        .saturating_mul(2)
        .min(32)
}

fn json_path(value: &str) -> std::result::Result<PathBuf, String> {
    let path = PathBuf::from(value);
    if crate::path::has_extension(&path, "json") {
        Ok(path)
    } else {
        Err("unpack requires an atlas.json file".to_owned())
    }
}
