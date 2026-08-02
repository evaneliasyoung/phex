use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use image::{RgbaImage, imageops};
use unicode_normalization::UnicodeNormalization;

use super::Options;
use crate::{
    imageutil::{self, hash_image},
    phaser::{Rect, Size},
};

#[derive(Clone, Debug)]
pub(crate) struct Sprite {
    pub(crate) name: String,
    pub(crate) full_size: Size,
    pub(crate) trimmed: RgbaImage,
    pub(crate) trim_bounds: Rect,
    pub(crate) was_trimmed: bool,
    pub(crate) hash: [u8; 16],
}

pub(crate) fn load_images(
    root: &Path,
    paths: &[PathBuf],
    options: &Options,
    progress: Option<&indicatif::ProgressBar>,
) -> Result<Vec<Sprite>> {
    options.validate()?;
    let mut sprites = Vec::with_capacity(paths.len());
    let mut names = HashSet::with_capacity(paths.len());

    for path in paths {
        let image = imageutil::decode_path(path)?;
        let full_size = Size {
            w: image.width(),
            h: image.height(),
        };
        let (trimmed, trim_bounds, was_trimmed) = if options.trim {
            trim(image, options.trim_threshold)
        } else {
            (
                image,
                Rect {
                    x: 0,
                    y: 0,
                    w: full_size.w,
                    h: full_size.h,
                },
                false,
            )
        };

        let relative = path
            .strip_prefix(root)
            .with_context(|| format!("failed to determine frame name for {}", path.display()))?;
        let mut name_path = relative.to_path_buf();
        name_path.set_extension("");
        let name = crate::path::portable_relative_name(&name_path)?;

        let collision_key: String = name.nfc().flat_map(char::to_lowercase).collect();
        if !names.insert(collision_key) {
            bail!("duplicate frame name {name:?} after removing file extensions");
        }

        let hash = hash_image(&trimmed);
        if let Some(bar) = progress {
            bar.set_message(name.clone());
            bar.inc(1);
        }
        sprites.push(Sprite {
            name,
            full_size,
            trimmed,
            trim_bounds,
            was_trimmed,
            hash,
        });
    }
    Ok(sprites)
}

fn trim(image: RgbaImage, threshold: u8) -> (RgbaImage, Rect, bool) {
    let mut min_x = image.width();
    let mut min_y = image.height();
    let mut max_x = None;
    let mut max_y = None;

    for (x, y, pixel) in image.enumerate_pixels() {
        if pixel.0[3] >= threshold {
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = Some(max_x.map_or(x, |current: u32| current.max(x)));
            max_y = Some(max_y.map_or(y, |current: u32| current.max(y)));
        }
    }

    let (Some(max_x), Some(max_y)) = (max_x, max_y) else {
        return (
            RgbaImage::new(1, 1),
            Rect {
                x: 0,
                y: 0,
                w: 1,
                h: 1,
            },
            true,
        );
    };
    let bounds = Rect {
        x: min_x,
        y: min_y,
        w: max_x - min_x + 1,
        h: max_y - min_y + 1,
    };
    let was_trimmed =
        bounds.x != 0 || bounds.y != 0 || bounds.w != image.width() || bounds.h != image.height();
    let trimmed = if was_trimmed {
        imageops::crop_imm(&image, bounds.x, bounds.y, bounds.w, bounds.h).to_image()
    } else {
        image
    };
    (trimmed, bounds, was_trimmed)
}

pub(super) struct CanonicalSprites {
    pub(super) indices: Vec<usize>,
    pub(super) aliases: Vec<usize>,
}

pub(super) fn canonicalize(sprites: &[Sprite], dedupe: bool) -> CanonicalSprites {
    if !dedupe {
        let indices: Vec<_> = (0..sprites.len()).collect();
        return CanonicalSprites {
            aliases: indices.clone(),
            indices,
        };
    }

    let mut seen: HashMap<[u8; 16], Vec<usize>> = HashMap::new();
    let mut aliases = Vec::with_capacity(sprites.len());
    let mut indices = Vec::new();

    for (sprite_index, sprite) in sprites.iter().enumerate() {
        let existing = seen.get(&sprite.hash).and_then(|indices| {
            indices.iter().copied().find(|&index| {
                let candidate = &sprites[index];
                candidate.trimmed.dimensions() == sprite.trimmed.dimensions()
                    && candidate.trimmed.as_raw() == sprite.trimmed.as_raw()
            })
        });
        if let Some(index) = existing {
            aliases.push(index);
        } else {
            aliases.push(sprite_index);
            indices.push(sprite_index);
            seen.entry(sprite.hash).or_default().push(sprite_index);
        }
    }
    CanonicalSprites { indices, aliases }
}

#[cfg(test)]
mod tests {
    use image::{Rgba, RgbaImage};

    use super::*;

    #[test]
    fn trimming_uses_an_inclusive_alpha_threshold() {
        let mut image = RgbaImage::new(4, 1);
        image.put_pixel(0, 0, Rgba([255, 0, 0, 1]));
        image.put_pixel(1, 0, Rgba([0, 255, 0, 2]));

        let (trimmed, bounds, was_trimmed) = trim(image, 2);

        assert_eq!(trimmed.dimensions(), (1, 1));
        assert_eq!(
            bounds,
            Rect {
                x: 1,
                y: 0,
                w: 1,
                h: 1
            }
        );
        assert!(was_trimmed);
    }

    #[test]
    fn trimming_reuses_the_image_when_bounds_are_unchanged() {
        let image = RgbaImage::from_pixel(3, 2, Rgba([1, 2, 3, 255]));
        let original_buffer = image.as_raw().as_ptr();
        let (trimmed, _, was_trimmed) = trim(image, 1);
        assert!(!was_trimmed);
        assert_eq!(trimmed.as_raw().as_ptr(), original_buffer);
    }

    #[test]
    fn transparent_images_use_a_trimmed_unit_frame() {
        let image = RgbaImage::new(3, 2);
        let (trimmed, bounds, was_trimmed) = trim(image, 1);

        assert_eq!(trimmed.dimensions(), (1, 1));
        assert_eq!(
            bounds,
            Rect {
                x: 0,
                y: 0,
                w: 1,
                h: 1
            }
        );
        assert!(was_trimmed);
    }

    #[test]
    fn dedupe_verifies_pixels_after_a_hash_match() {
        let make = |name: &str, color: Rgba<u8>| Sprite {
            name: name.to_owned(),
            full_size: Size { w: 1, h: 1 },
            trimmed: RgbaImage::from_pixel(1, 1, color),
            trim_bounds: Rect {
                x: 0,
                y: 0,
                w: 1,
                h: 1,
            },
            was_trimmed: false,
            hash: [7; 16],
        };
        let sprites = [
            make("first", Rgba([1, 2, 3, 4])),
            make("second", Rgba([9, 8, 7, 6])),
            make("third", Rgba([1, 2, 3, 4])),
        ];

        let canonical = canonicalize(&sprites, true);

        assert_eq!(canonical.indices, vec![0, 1]);
        assert_eq!(canonical.aliases, vec![0, 1, 0]);
    }
}
