use std::collections::HashSet;

use anyhow::{Context, Result, bail};
use unicode_normalization::UnicodeNormalization;

use crate::{imageutil, path::portable_path, phaser::Atlas};

pub(super) fn validate_atlas(atlas: &Atlas) -> Result<usize> {
    let mut outputs = HashSet::new();
    let mut total = 0usize;

    for (texture_index, texture) in atlas.textures.iter().enumerate() {
        let label = format!("texture {texture_index} ({:?})", texture.image);
        portable_path(&texture.image).with_context(|| format!("invalid image name for {label}"))?;
        imageutil::validate_dimensions(texture.size.w, texture.size.h, &format!("{label} size"))?;
        if !texture.scale.is_finite() || texture.scale <= 0.0 {
            bail!("{label} has an invalid scale");
        }

        for (frame_index, frame) in texture.frames.iter().enumerate() {
            let frame_label = format!("frame {frame_index} ({:?})", frame.filename);
            if frame.rotated {
                bail!("{frame_label} is rotated; rotated frames are not supported");
            }
            portable_path(&frame.filename)
                .with_context(|| format!("invalid name for {frame_label}"))?;
            let output_key = format!(
                "{}.png",
                frame
                    .filename
                    .nfc()
                    .flat_map(char::to_lowercase)
                    .collect::<String>()
            );
            if !outputs.insert(output_key) {
                bail!("duplicate frame output name {:?}", frame.filename);
            }

            imageutil::validate_dimensions(
                frame.source_size.w,
                frame.source_size.h,
                &format!("{frame_label} sourceSize"),
            )?;
            frame
                .frame
                .validate_within(texture.size, &format!("{frame_label} frame"))?;
            frame.sprite_source_size.validate_within(
                frame.source_size,
                &format!("{frame_label} spriteSourceSize"),
            )?;
            if frame.frame.w != frame.sprite_source_size.w
                || frame.frame.h != frame.sprite_source_size.h
            {
                bail!("{frame_label} frame and spriteSourceSize dimensions differ");
            }
            total = total
                .checked_add(1)
                .ok_or_else(|| anyhow::anyhow!("atlas frame count overflows"))?;
        }
    }
    Ok(total)
}
