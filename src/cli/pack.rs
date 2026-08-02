use std::{
    fs::File,
    io::{IsTerminal, Read},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use clap::Args;
use walkdir::WalkDir;

use crate::pack::{self, Options};

#[derive(Debug, Args)]
pub(super) struct PackArgs {
    /// Directory containing source images
    input_dir: PathBuf,

    /// The name of the sprite sheets and atlas file
    #[arg(short = 'n', long = "name", default_value = "atlas")]
    name: String,

    /// Output directory for atlas and images
    #[arg(short = 'o', long = "output", default_value = "./output")]
    output_dir: PathBuf,

    /// Disable progress bars
    #[arg(long)]
    no_progress: bool,

    #[command(flatten)]
    options: Options,
}

pub(super) fn run(args: PackArgs) -> Result<()> {
    crate::path::validate_component(&args.name).context("invalid atlas name")?;
    if !args.input_dir.is_dir() {
        bail!(
            "input path is not a directory: {}",
            args.input_dir.display()
        );
    }
    let options = args.options;
    options.validate()?;
    reject_output_inside_input(&args.input_dir, &args.output_dir)?;
    let files = find_image_files(&args.input_dir)?;
    if files.is_empty() {
        bail!("no image files found in {}", args.input_dir.display());
    }

    let show_progress = !args.no_progress && std::io::stdout().is_terminal();
    let mut progress = crate::progress::Progress::new(files.len(), show_progress, "loading")?;
    let sprites = pack::load_images(&args.input_dir, &files, &options, progress.bar())
        .context("failed to load input images")?;
    progress.finish();
    let mut progress =
        crate::progress::Progress::new(pack::candidate_count(&options), show_progress, "packing")?;
    let packing =
        pack::pack(sprites, &options, progress.bar()).context("failed to pack sprites")?;
    progress.finish();

    let mut progress =
        crate::progress::Progress::new(packing.sheet_count(), show_progress, "writing")?;
    pack::save_atlas(&packing, &args.name, &args.output_dir, progress.bar())
        .context("failed to write atlas")?;
    progress.finish();

    let sprite_noun = if packing.sprite_count() == 1 {
        "sprite"
    } else {
        "sprites"
    };
    let sheet_noun = if packing.sheet_count() == 1 {
        "sheet"
    } else {
        "sheets"
    };
    println!(
        "Packed {} {} into {} {}",
        packing.sprite_count(),
        sprite_noun,
        packing.sheet_count(),
        sheet_noun,
    );
    Ok(())
}

fn find_image_files(root: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in WalkDir::new(root).follow_links(false) {
        let entry = entry.with_context(|| format!("failed to walk {}", root.display()))?;
        if !entry.file_type().is_file() {
            continue;
        }
        let mut file = File::open(entry.path())
            .with_context(|| format!("failed to inspect {}", entry.path().display()))?;
        let mut header = [0_u8; 32];
        let count = file
            .read(&mut header)
            .with_context(|| format!("failed to inspect {}", entry.path().display()))?;
        if crate::imageutil::detected_format(&header[..count]).is_some() {
            files.push(entry.into_path());
        }
    }
    files.sort();
    Ok(files)
}

fn reject_output_inside_input(input: &Path, output: &Path) -> Result<()> {
    let input = input
        .canonicalize()
        .with_context(|| format!("failed to resolve input directory {}", input.display()))?;
    let output = resolve_future_path(output)?;
    if output.starts_with(&input) {
        bail!("output directory must not be the input directory or one of its descendants");
    }
    Ok(())
}

fn resolve_future_path(path: &Path) -> Result<PathBuf> {
    let mut resolved = if path.is_absolute() {
        PathBuf::new()
    } else {
        std::env::current_dir()?.canonicalize()?
    };
    for component in path.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                resolved.pop();
            }
            std::path::Component::Normal(value) => {
                let candidate = resolved.join(value);
                if candidate.exists() {
                    resolved = candidate.canonicalize().with_context(|| {
                        format!("failed to resolve output path {}", path.display())
                    })?;
                } else {
                    resolved.push(value);
                }
            }
            component => resolved.push(component.as_os_str()),
        }
    }
    Ok(resolved)
}
