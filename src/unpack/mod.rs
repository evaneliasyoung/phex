mod frame;
mod texture;
mod validation;

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use rayon::ThreadPoolBuilder;

use crate::{phaser::Atlas, progress::Progress};

use self::{frame::output_path, texture::unpack_texture, validation::validate_atlas};

const MAX_WORKERS: usize = 256;
const MAX_IN_FLIGHT_FRAME_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Summary {
    pub(crate) frames: usize,
    pub(crate) textures: usize,
}

pub(crate) fn run(
    atlas_path: &Path,
    output_dir: Option<&Path>,
    workers: usize,
    show_progress: bool,
) -> Result<Summary> {
    if workers == 0 || workers > MAX_WORKERS {
        bail!("workers must be between 1 and {MAX_WORKERS}");
    }

    let file = fs::File::open(atlas_path)
        .with_context(|| format!("failed to open atlas {}", atlas_path.display()))?;
    let atlas: Atlas = serde_json::from_reader(std::io::BufReader::new(file))
        .with_context(|| format!("invalid atlas JSON: {}", atlas_path.display()))?;
    let total_frames = validate_atlas(&atlas)?;
    let worker_count = effective_worker_count(&atlas, workers, total_frames);
    let pool = ThreadPoolBuilder::new()
        .num_threads(worker_count)
        .thread_name(|index| format!("phex-unpack-{index}"))
        .build()
        .context("failed to create unpack worker pool")?;
    let input_dir = atlas_path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
        .canonicalize()
        .with_context(|| {
            format!(
                "failed to resolve atlas directory for {}",
                atlas_path.display()
            )
        })?;
    let default_output;
    let output_dir = match output_dir {
        Some(path) => path,
        None => {
            default_output = default_output_dir(atlas_path)?;
            &default_output
        }
    };

    fs::create_dir_all(output_dir)
        .with_context(|| format!("failed to create output directory {}", output_dir.display()))?;
    let output_dir = output_dir.canonicalize().with_context(|| {
        format!(
            "failed to resolve output directory {}",
            output_dir.display()
        )
    })?;

    protect_inputs(&atlas, atlas_path, &input_dir, &output_dir)?;
    let mut progress = Progress::new(total_frames, show_progress, "unpack")?;
    for texture in &atlas.textures {
        unpack_texture(texture, &input_dir, &output_dir, &pool, progress.bar())?;
    }
    progress.finish();

    Ok(Summary {
        frames: total_frames,
        textures: atlas.textures.len(),
    })
}

fn protect_inputs(
    atlas: &Atlas,
    atlas_path: &Path,
    input_dir: &Path,
    output_dir: &Path,
) -> Result<()> {
    let mut inputs = HashSet::new();
    inputs.insert(
        atlas_path
            .canonicalize()
            .context("failed to resolve atlas path")?,
    );
    for texture in &atlas.textures {
        let path = input_dir.join(crate::path::portable_path(&texture.image)?);
        let resolved = path
            .canonicalize()
            .with_context(|| format!("failed to resolve texture sheet {}", path.display()))?;
        if !resolved.starts_with(input_dir) {
            bail!(
                "texture sheet escapes the atlas directory through a symbolic link: {}",
                resolved.display()
            );
        }
        inputs.insert(resolved);
    }
    for frame in atlas.textures.iter().flat_map(|texture| &texture.frames) {
        let target = output_path(output_dir, &frame.filename)?;
        if target.exists() {
            let resolved = target
                .canonicalize()
                .with_context(|| format!("failed to resolve output {}", target.display()))?;
            if inputs.contains(&resolved) {
                bail!(
                    "frame output would overwrite atlas input: {}",
                    target.display()
                );
            }
        }
        if let Some(parent) = target.parent().filter(|parent| parent.exists()) {
            let resolved = parent.canonicalize()?.join(target.file_name().unwrap());
            if inputs.contains(&resolved) {
                bail!(
                    "frame output would overwrite atlas input: {}",
                    target.display()
                );
            }
        }
    }
    Ok(())
}

fn effective_worker_count(atlas: &Atlas, requested: usize, total_frames: usize) -> usize {
    let largest_frame_bytes = atlas
        .textures
        .iter()
        .flat_map(|texture| &texture.frames)
        .map(|frame| {
            (u64::from(frame.source_size.w) * u64::from(frame.source_size.h)).saturating_mul(4)
        })
        .max()
        .unwrap_or(1);
    let memory_workers = (MAX_IN_FLIGHT_FRAME_BYTES / largest_frame_bytes).max(1) as usize;
    requested.min(total_frames.max(1)).min(memory_workers)
}

fn default_output_dir(atlas_path: &Path) -> Result<PathBuf> {
    let file_name = atlas_path
        .file_name()
        .ok_or_else(|| anyhow::anyhow!("atlas path has no file name: {}", atlas_path.display()))?;
    let name = if crate::path::has_extension(atlas_path, "json") {
        atlas_path.file_stem().unwrap_or(file_name)
    } else {
        file_name
    };
    if name.is_empty() {
        bail!("atlas file name produces an empty output directory name");
    }
    Ok(atlas_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(name))
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeMap, fs};

    use image::{Rgba, RgbaImage};

    use super::*;
    use crate::{
        imageutil,
        phaser::{Frame, Rect, Size, Texture},
    };

    fn frame(filename: &str) -> Frame {
        Frame {
            filename: filename.to_owned(),
            frame: Rect {
                x: 0,
                y: 0,
                w: 2,
                h: 1,
            },
            rotated: false,
            source_size: Size { w: 4, h: 3 },
            sprite_source_size: Rect {
                x: 1,
                y: 1,
                w: 2,
                h: 1,
            },
            trimmed: true,
        }
    }

    fn atlas(filename: &str) -> Atlas {
        Atlas {
            meta: BTreeMap::new(),
            textures: vec![Texture {
                format: "RGBA8888".to_owned(),
                frames: vec![frame(filename)],
                image: "sheet.png".to_owned(),
                scale: 1.0,
                size: Size { w: 2, h: 1 },
            }],
        }
    }

    #[test]
    fn rejects_bad_workers_and_rotated_frames() {
        let directory = tempfile::tempdir().unwrap();
        let atlas_path = directory.path().join("pack.json");
        fs::write(&atlas_path, serde_json::to_vec(&atlas("sprite")).unwrap()).unwrap();
        assert!(run(&atlas_path, None, 0, false).is_err());

        let mut rotated = atlas("sprite");
        rotated.textures[0].frames[0].rotated = true;
        fs::write(&atlas_path, serde_json::to_vec(&rotated).unwrap()).unwrap();
        assert!(run(&atlas_path, None, 1, false).is_err());
    }

    #[test]
    fn sizes_worker_pool_for_frame_count_and_memory_budget() {
        let mut atlas = atlas("sprite");
        assert_eq!(effective_worker_count(&atlas, 8, 1), 1);

        let large_frame = Frame {
            filename: "large".to_owned(),
            source_size: Size { w: 4096, h: 4096 },
            ..frame("large")
        };
        atlas.textures[0].frames = vec![large_frame; 10];
        assert_eq!(effective_worker_count(&atlas, 8, 10), 4);

        atlas.textures[0].frames.clear();
        assert_eq!(effective_worker_count(&atlas, 8, 0), 1);
    }

    #[test]
    fn rejects_overwriting_a_texture_before_writing_any_frames() {
        let directory = tempfile::tempdir().unwrap();
        let atlas_path = directory.path().join("pack.json");
        let sheet_path = directory.path().join("sheet.png");
        RgbaImage::new(2, 1).save(&sheet_path).unwrap();
        let original = fs::read(&sheet_path).unwrap();
        let mut data = atlas("first");
        data.textures[0].frames.push(frame("sheet"));
        fs::write(&atlas_path, serde_json::to_vec(&data).unwrap()).unwrap();
        let error = run(&atlas_path, Some(directory.path()), 1, false).unwrap_err();
        assert!(error.to_string().contains("overwrite atlas input"));
        assert_eq!(fs::read(sheet_path).unwrap(), original);
        assert!(!directory.path().join("first.png").exists());
    }

    #[test]
    fn reconstructs_straight_rgba_in_default_output_directory() {
        let directory = tempfile::tempdir().unwrap();
        let atlas_path = directory.path().join("pack.JSON");
        let mut sheet = RgbaImage::new(2, 1);
        sheet.put_pixel(0, 0, Rgba([100, 50, 25, 128]));
        sheet.put_pixel(1, 0, Rgba([7, 8, 9, 255]));
        sheet.save(directory.path().join("sheet.png")).unwrap();
        fs::write(
            &atlas_path,
            serde_json::to_vec(&atlas("nested/sprite")).unwrap(),
        )
        .unwrap();

        let summary = run(&atlas_path, None, 8, false).unwrap();

        assert_eq!(
            summary,
            Summary {
                frames: 1,
                textures: 1
            }
        );
        let sprite =
            imageutil::decode_path(&directory.path().join("pack/nested/sprite.png")).unwrap();
        assert_eq!(sprite.dimensions(), (4, 3));
        assert_eq!(*sprite.get_pixel(0, 0), Rgba([0, 0, 0, 0]));
        assert_eq!(*sprite.get_pixel(1, 1), Rgba([100, 50, 25, 128]));
        assert_eq!(*sprite.get_pixel(2, 1), Rgba([7, 8, 9, 255]));
    }
}
