use std::path::Path;

use anyhow::{Context, Result, bail};
use indicatif::ProgressBar;
use rayon::{ThreadPool, prelude::*};

use crate::{imageutil, path::portable_path, phaser::Texture};

use super::frame::unpack_frame;

pub(super) fn unpack_texture(
    texture: &Texture,
    input_dir: &Path,
    output_dir: &Path,
    pool: &ThreadPool,
    progress: Option<&ProgressBar>,
) -> Result<()> {
    let image_path = input_dir.join(portable_path(&texture.image)?);
    let image_path = image_path
        .canonicalize()
        .with_context(|| format!("failed to resolve texture sheet {}", image_path.display()))?;
    if !image_path.starts_with(input_dir) {
        bail!(
            "texture sheet escapes the atlas directory through a symbolic link: {}",
            image_path.display()
        );
    }
    let sheet = imageutil::decode_path(&image_path)?;
    if sheet.width() != texture.size.w || sheet.height() != texture.size.h {
        bail!(
            "texture {:?} declares {}x{} but decoded as {}x{}",
            texture.image,
            texture.size.w,
            texture.size.h,
            sheet.width(),
            sheet.height()
        );
    }
    if texture.frames.is_empty() {
        return Ok(());
    }

    pool.install(|| {
        texture.frames.par_iter().try_for_each(|frame| {
            unpack_frame(frame, &sheet, output_dir)?;
            if let Some(progress) = progress {
                progress.set_message(frame.filename.clone());
                progress.inc(1);
            }
            Ok::<(), anyhow::Error>(())
        })
    })
    .with_context(|| format!("failed to unpack texture {:?}", texture.image))
}
