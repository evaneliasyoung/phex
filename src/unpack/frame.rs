use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use image::{
    ExtendedColorType, GenericImage, GenericImageView, ImageEncoder, RgbaImage,
    codecs::png::PngEncoder,
};

use crate::{path::portable_path, phaser::Frame};

pub(super) fn output_path(output_dir: &Path, filename: &str) -> Result<PathBuf> {
    let mut path = output_dir.join(portable_path(filename)?);
    let mut name = path
        .file_name()
        .ok_or_else(|| anyhow::anyhow!("frame name has no file name: {filename:?}"))?
        .to_os_string();
    name.push(".png");
    path.set_file_name(name);
    Ok(path)
}

pub(super) fn unpack_frame(frame: &Frame, sheet: &RgbaImage, output_dir: &Path) -> Result<()> {
    let output_path = output_path(output_dir, &frame.filename)?;
    let parent = output_path
        .parent()
        .ok_or_else(|| anyhow::anyhow!("output path has no parent: {}", output_path.display()))?;
    let mut existing_parent = parent;
    while !existing_parent.exists() {
        existing_parent = existing_parent.parent().ok_or_else(|| {
            anyhow::anyhow!("output path has no existing ancestor: {}", parent.display())
        })?;
    }
    let resolved_existing = existing_parent.canonicalize().with_context(|| {
        format!(
            "failed to resolve output ancestor {}",
            existing_parent.display()
        )
    })?;
    if !resolved_existing.starts_with(output_dir) {
        bail!(
            "frame output escapes the output directory through a symbolic link: {:?}",
            frame.filename
        );
    }
    fs::create_dir_all(parent)
        .with_context(|| format!("failed to create output directory {}", parent.display()))?;
    let resolved_parent = parent
        .canonicalize()
        .with_context(|| format!("failed to resolve output directory {}", parent.display()))?;
    if !resolved_parent.starts_with(output_dir) {
        bail!(
            "frame output escapes the output directory through a symbolic link: {:?}",
            frame.filename
        );
    }

    let mut sprite = RgbaImage::new(frame.source_size.w, frame.source_size.h);
    let source = sheet.view(frame.frame.x, frame.frame.y, frame.frame.w, frame.frame.h);
    sprite
        .copy_from(
            &*source,
            frame.sprite_source_size.x,
            frame.sprite_source_size.y,
        )
        .with_context(|| format!("failed to copy pixels for frame {:?}", frame.filename))?;

    let mut temporary = tempfile::NamedTempFile::new_in(parent)
        .with_context(|| format!("failed to create temporary file in {}", parent.display()))?;
    PngEncoder::new(temporary.as_file_mut())
        .write_image(
            sprite.as_raw(),
            sprite.width(),
            sprite.height(),
            ExtendedColorType::Rgba8,
        )
        .with_context(|| format!("failed to encode frame {:?} as PNG", frame.filename))?;
    temporary
        .as_file_mut()
        .flush()
        .with_context(|| format!("failed to flush frame {:?}", frame.filename))?;
    temporary.persist(&output_path).map_err(|error| {
        anyhow::anyhow!(
            "failed to replace output file {}: {}",
            output_path.display(),
            error.error
        )
    })?;
    Ok(())
}
