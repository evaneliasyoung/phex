use std::{
    collections::HashSet,
    fs,
    io::{BufWriter, Write},
    path::Path,
};

use anyhow::{Context, Result, bail};
use image::{ExtendedColorType, RgbaImage, codecs::webp::WebPEncoder, imageops};
use tempfile::NamedTempFile;

#[cfg(test)]
use super::{PackedSprite, Sprite};
use super::{Packing, Sheet};
use crate::{
    imageutil,
    phaser::{Atlas, Frame, Rect, Texture},
};

const APP_URL: &str = "https://github.com/evaneliasyoung/phex";

pub(crate) fn save_atlas(
    packing: &Packing,
    pack_name: &str,
    output_dir: &Path,
    progress: Option<&indicatif::ProgressBar>,
) -> Result<()> {
    validate_pack_name(pack_name)?;
    fs::create_dir_all(output_dir)
        .with_context(|| format!("failed to create output directory {}", output_dir.display()))?;
    let atlas = build_atlas(packing, pack_name)?;
    let mut staged_sheets = Vec::with_capacity(packing.sheets.len());
    for (index, sheet) in packing.sheets.iter().enumerate() {
        let image = render_sheet(packing, sheet, index)?;
        let path = output_dir.join(&atlas.textures[index].image);
        let temp = stage_file(&path, |writer| {
            WebPEncoder::new_lossless(writer)
                .encode(
                    image.as_raw(),
                    image.width(),
                    image.height(),
                    ExtendedColorType::Rgba8,
                )
                .context("failed to encode sheet")
        })?;
        if let Some(bar) = progress {
            bar.set_message(atlas.textures[index].image.clone());
            bar.inc(1);
        }
        staged_sheets.push((temp, path));
    }

    let json_path = output_dir.join(format!("{pack_name}.json"));
    let staged_json = stage_file(&json_path, |writer| {
        let formatter = serde_json::ser::PrettyFormatter::with_indent(b"    ");
        let mut serializer = serde_json::Serializer::with_formatter(writer, formatter);
        serde::Serialize::serialize(&atlas, &mut serializer).context("failed to serialize atlas")
    })?;

    for (temp, path) in staged_sheets {
        persist(temp, &path)?;
    }
    persist(staged_json, &json_path)?;
    remove_obsolete_sheets(output_dir, pack_name, packing.sheets.len())
}

fn remove_obsolete_sheets(output_dir: &Path, pack_name: &str, sheet_count: usize) -> Result<()> {
    let prefix = format!("{pack_name}-");
    for entry in fs::read_dir(output_dir)
        .with_context(|| format!("failed to list output directory {}", output_dir.display()))?
    {
        let entry = entry.context("failed to read output directory entry")?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let name = entry.file_name();
        let Some(index) = name
            .to_str()
            .and_then(|name| name.strip_prefix(&prefix))
            .and_then(|name| name.strip_suffix(".webp"))
            .filter(|index| !index.is_empty() && index.bytes().all(|byte| byte.is_ascii_digit()))
            .and_then(|index| index.parse::<usize>().ok())
        else {
            continue;
        };
        if index >= sheet_count {
            fs::remove_file(entry.path()).with_context(|| {
                format!("failed to remove obsolete sheet {}", entry.path().display())
            })?;
        }
    }
    Ok(())
}

fn stage_file(
    path: &Path,
    write: impl FnOnce(&mut dyn Write) -> Result<()>,
) -> Result<NamedTempFile> {
    let directory = path
        .parent()
        .ok_or_else(|| anyhow::anyhow!("output path has no parent: {}", path.display()))?;
    let mut temporary = NamedTempFile::new_in(directory)
        .with_context(|| format!("failed to create temporary file for {}", path.display()))?;
    {
        let mut writer = BufWriter::new(temporary.as_file_mut());
        write(&mut writer)?;
        writer
            .flush()
            .with_context(|| format!("failed to flush temporary file for {}", path.display()))?;
    }
    temporary
        .as_file()
        .sync_all()
        .with_context(|| format!("failed to sync temporary file for {}", path.display()))?;
    Ok(temporary)
}

fn persist(temporary: NamedTempFile, path: &Path) -> Result<()> {
    temporary
        .persist(path)
        .map_err(|error| error.error)
        .with_context(|| format!("failed to replace output file {}", path.display()))?;
    Ok(())
}

fn validate_pack_name(name: &str) -> Result<()> {
    crate::path::validate_component(name)
}

fn render_sheet(packing: &Packing, sheet: &Sheet, sheet_index: usize) -> Result<RgbaImage> {
    imageutil::validate_dimensions(sheet.size.w, sheet.size.h, &format!("sheet {sheet_index}"))?;

    let mut canvas = RgbaImage::new(sheet.size.w, sheet.size.h);
    for &packed_index in &sheet.sprites {
        let placement = packing.packed.get(packed_index).with_context(|| {
            format!("sheet {sheet_index} refers to missing packed sprite {packed_index}")
        })?;
        let sprite = packing
            .sprites
            .get(placement.sprite_index)
            .with_context(|| {
                format!(
                    "packed sprite {packed_index} refers to missing sprite {}",
                    placement.sprite_index
                )
            })?;
        if placement.sheet_index != sheet_index {
            bail!(
                "sprite {:?} is listed on sheet {sheet_index} but refers to sheet {}",
                sprite.name,
                placement.sheet_index
            );
        }
        if placement.rect.w != sprite.trimmed.width() || placement.rect.h != sprite.trimmed.height()
        {
            bail!(
                "packed dimensions for sprite {:?} do not match its image",
                sprite.name
            );
        }
        placement
            .rect
            .validate_within(sheet.size, &format!("sprite {:?}", sprite.name))?;
        imageops::replace(
            &mut canvas,
            &sprite.trimmed,
            i64::from(placement.rect.x),
            i64::from(placement.rect.y),
        );
    }
    Ok(canvas)
}

fn build_atlas(packing: &Packing, pack_name: &str) -> Result<Atlas> {
    if packing.aliases.len() != packing.sprites.len() {
        bail!(
            "packing has {} sprites but {} aliases",
            packing.sprites.len(),
            packing.aliases.len()
        );
    }

    let mut packed_by_sprite = vec![None; packing.sprites.len()];
    for (packed_index, placement) in packing.packed.iter().enumerate() {
        let sprite = packing
            .sprites
            .get(placement.sprite_index)
            .with_context(|| {
                format!(
                    "packed sprite {packed_index} refers to missing sprite {}",
                    placement.sprite_index
                )
            })?;
        if placement.sheet_index >= packing.sheets.len() {
            bail!(
                "packed sprite {:?} refers to missing sheet {}",
                sprite.name,
                placement.sheet_index
            );
        }
        if packed_by_sprite[placement.sprite_index]
            .replace(placement)
            .is_some()
        {
            bail!("sprite {:?} was packed more than once", sprite.name);
        }
    }

    let mut listed = vec![false; packing.packed.len()];
    for (sheet_index, sheet) in packing.sheets.iter().enumerate() {
        for &packed_index in &sheet.sprites {
            let placement = packing.packed.get(packed_index).with_context(|| {
                format!("sheet {sheet_index} refers to missing packed sprite {packed_index}")
            })?;
            if std::mem::replace(&mut listed[packed_index], true) {
                bail!("packed sprite {packed_index} is listed on more than one sheet");
            }
            if placement.sheet_index != sheet_index {
                bail!(
                    "packed sprite {packed_index} is listed on sheet {sheet_index} but refers to sheet {}",
                    placement.sheet_index
                );
            }
        }
    }
    if let Some(missing) = listed.iter().position(|listed| !listed) {
        bail!("packed sprite {missing} is not listed on a sheet");
    }

    let mut seen_original = HashSet::with_capacity(packing.sprites.len());
    let mut frames = vec![Vec::new(); packing.sheets.len()];
    for (sprite_index, sprite) in packing.sprites.iter().enumerate() {
        if !seen_original.insert(sprite.name.as_str()) {
            bail!("duplicate original sprite name {:?}", sprite.name);
        }
        sprite.trim_bounds.validate_within(
            sprite.full_size,
            &format!("trim bounds for sprite {:?}", sprite.name),
        )?;
        if sprite.trimmed.dimensions() != (sprite.trim_bounds.w, sprite.trim_bounds.h) {
            bail!(
                "trimmed image dimensions for sprite {:?} do not match its trim bounds",
                sprite.name
            );
        }
        let canonical_index = *packing
            .aliases
            .get(sprite_index)
            .with_context(|| format!("missing alias for sprite {:?}", sprite.name))?;
        let canonical_sprite = packing.sprites.get(canonical_index).with_context(|| {
            format!(
                "alias for sprite {:?} refers to missing sprite {canonical_index}",
                sprite.name
            )
        })?;
        let placement = packed_by_sprite
            .get(canonical_index)
            .and_then(|placement| *placement)
            .with_context(|| {
                format!(
                    "alias for sprite {:?} refers to unpacked sprite {:?}",
                    sprite.name, canonical_sprite.name
                )
            })?;
        if sprite.trimmed.dimensions() != canonical_sprite.trimmed.dimensions() {
            bail!(
                "sprite {:?} and its canonical sprite {:?} have different dimensions",
                sprite.name,
                canonical_sprite.name
            );
        }
        let frame = Rect {
            x: placement.rect.x,
            y: placement.rect.y,
            w: sprite.trim_bounds.w,
            h: sprite.trim_bounds.h,
        };
        frame.validate_within(
            packing.sheets[placement.sheet_index].size,
            &format!("frame for sprite {:?}", sprite.name),
        )?;
        frames[placement.sheet_index].push(Frame {
            filename: sprite.name.clone(),
            frame,
            rotated: false,
            source_size: sprite.full_size,
            sprite_source_size: sprite.trim_bounds,
            trimmed: sprite.was_trimmed,
        });
    }

    let mut meta = std::collections::BTreeMap::new();
    meta.insert("app".to_owned(), APP_URL.to_owned());
    meta.insert("version".to_owned(), env!("CARGO_PKG_VERSION").to_owned());
    let textures = packing
        .sheets
        .iter()
        .enumerate()
        .map(|(index, sheet)| Texture {
            format: "RGBA8888".to_owned(),
            frames: std::mem::take(&mut frames[index]),
            image: format!("{pack_name}-{index}.webp"),
            scale: 1.0,
            size: sheet.size,
        })
        .collect();
    Ok(Atlas { meta, textures })
}

#[cfg(test)]
mod tests {
    use image::Rgba;

    use super::*;
    use crate::phaser::Size;

    #[test]
    fn saves_exact_lossless_atlas_and_removes_obsolete_sheets() {
        let output = tempfile::tempdir().unwrap();
        fs::write(output.path().join("atlas-1.webp"), b"stale").unwrap();
        fs::write(output.path().join("atlas-extra.webp"), b"keep").unwrap();

        let mut pixels = RgbaImage::new(2, 1);
        pixels.put_pixel(0, 0, Rgba([255, 17, 33, 0]));
        pixels.put_pixel(1, 0, Rgba([0, 255, 0, 255]));
        let sprite = Sprite {
            name: "sprite".to_owned(),
            full_size: Size { w: 2, h: 1 },
            trimmed: pixels,
            trim_bounds: Rect {
                x: 0,
                y: 0,
                w: 2,
                h: 1,
            },
            was_trimmed: false,
            hash: [0; 16],
        };
        let alias = Sprite {
            name: "sprite-alias".to_owned(),
            ..sprite.clone()
        };
        let packed = vec![PackedSprite {
            sprite_index: 0,
            sheet_index: 0,
            rect: Rect {
                x: 0,
                y: 0,
                w: 2,
                h: 1,
            },
        }];
        let sheets = vec![Sheet {
            size: Size { w: 2, h: 1 },
            sprites: vec![0],
        }];
        let packing = Packing {
            sprites: vec![sprite, alias],
            aliases: vec![0, 0],
            packed,
            sheets,
        };

        save_atlas(&packing, "atlas", output.path(), None).unwrap();
        let json = fs::read_to_string(output.path().join("atlas.json")).unwrap();
        let atlas: Atlas = serde_json::from_str(&json).unwrap();

        let decoded = image::open(output.path().join(&atlas.textures[0].image))
            .unwrap()
            .into_rgba8();
        assert_eq!(decoded.get_pixel(0, 0), &Rgba([255, 17, 33, 0]));
        assert_eq!(decoded.get_pixel(1, 0), &Rgba([0, 255, 0, 255]));

        assert!(json.contains("\n    \"meta\""));
        assert!(json.contains(env!("CARGO_PKG_VERSION")));
        assert_eq!(atlas.meta["app"], APP_URL);
        assert_eq!(atlas.textures[0].image, "atlas-0.webp");
        assert_eq!(atlas.textures[0].format, "RGBA8888");
        assert_eq!(atlas.textures[0].frames[0].filename, "sprite");
        assert_eq!(atlas.textures[0].frames[1].filename, "sprite-alias");
        assert_eq!(
            atlas.textures[0].frames[0].frame,
            atlas.textures[0].frames[1].frame
        );

        assert!(!output.path().join("atlas-1.webp").exists());
        let old_sheet = atlas.textures[0].image.clone();
        save_atlas(&packing, "atlas", output.path(), None).unwrap();
        let updated: Atlas =
            serde_json::from_slice(&fs::read(output.path().join("atlas.json")).unwrap()).unwrap();
        assert_eq!(old_sheet, updated.textures[0].image);
        assert!(output.path().join(old_sheet).exists());
        assert!(output.path().join("atlas-extra.webp").exists());
    }
}
