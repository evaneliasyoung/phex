use std::cmp::Ordering;

use anyhow::{Context, Result, anyhow, bail};
use binpack2d::{
    BinPacker, Dimension,
    binpack::maxrects::{Heuristic, pack_bins},
};

use super::{Options, PackingHeuristic, Sprite};
use crate::phaser::{Rect, Size};

const SORT_ORDERS: &[SortOrder] = &[SortOrder::MaxSideThenArea, SortOrder::AreaThenMaxSide];
const INSERTION_STRATEGIES: &[bool] = &[false, true];

const ALL_HEURISTICS: &[Heuristic] = &[
    Heuristic::BestShortSideFit,
    Heuristic::BestLongSideFit,
    Heuristic::BestAreaFit,
    Heuristic::BottomLeftRule,
    Heuristic::ContactPointRule,
];
const SHORT_SIDE_FIT: &[Heuristic] = &[Heuristic::BestShortSideFit];
const LONG_SIDE_FIT: &[Heuristic] = &[Heuristic::BestLongSideFit];
const AREA_FIT: &[Heuristic] = &[Heuristic::BestAreaFit];
const BOTTOM_LEFT: &[Heuristic] = &[Heuristic::BottomLeftRule];
const CONTACT_POINT: &[Heuristic] = &[Heuristic::ContactPointRule];

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PackedSprite {
    pub(crate) sprite_index: usize,
    pub(crate) sheet_index: usize,
    pub(crate) rect: Rect,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Sheet {
    pub(crate) size: Size,
    pub(crate) sprites: Vec<usize>,
}

pub(super) fn candidate_count(options: &Options) -> usize {
    SORT_ORDERS.len() * maxrects_heuristics(options.heuristic).len() * INSERTION_STRATEGIES.len()
}

struct Layout {
    packed: Vec<PackedSprite>,
    sheets: Vec<Sheet>,
}

pub(crate) fn pack_sprites(
    sprites: &[Sprite],
    sprite_indices: &[usize],
    options: &Options,
    progress: Option<&indicatif::ProgressBar>,
) -> Result<(Vec<PackedSprite>, Vec<Sheet>)> {
    options.validate()?;
    let heuristics = maxrects_heuristics(options.heuristic);
    if sprite_indices.is_empty() {
        return Ok((
            Vec::new(),
            vec![Sheet {
                size: Size { w: 1, h: 1 },
                sprites: Vec::new(),
            }],
        ));
    }

    let mut selected = vec![false; sprites.len()];
    for &sprite_index in sprite_indices {
        let sprite = sprites
            .get(sprite_index)
            .ok_or_else(|| anyhow!("unknown canonical sprite index {sprite_index}"))?;
        if std::mem::replace(&mut selected[sprite_index], true) {
            bail!("canonical sprite index {sprite_index} is duplicated");
        }
        validate_sprite_size(sprite, options)?;
    }

    let variants = SORT_ORDERS
        .iter()
        .map(|&order| sort_sprites(sprites, sprite_indices, order));
    let mut best: Option<(PackingScore, Layout)> = None;

    for order in variants {
        for &heuristic in heuristics {
            for &optimized in INSERTION_STRATEGIES {
                let packing = pack_candidate(sprites, &order, options, heuristic, optimized)?;
                let score = score_packing(&packing.sheets)?;
                if let Some(bar) = progress {
                    bar.inc(1);
                }
                if best
                    .as_ref()
                    .is_none_or(|(best_score, _)| score < *best_score)
                {
                    best = Some((score, packing));
                }
            }
        }
    }

    let (_, best) = best.ok_or_else(|| anyhow!("failed to pack sprites"))?;
    Ok((best.packed, best.sheets))
}

fn pack_candidate(
    sprites: &[Sprite],
    order: &[usize],
    options: &Options,
    heuristic: Heuristic,
    optimized: bool,
) -> Result<Layout> {
    let dimensions = order
        .iter()
        .map(|&sprite_index| {
            let size = sprite_size(&sprites[sprite_index]);
            let width = checked_add(size.w, options.padding, "padded sprite width")?;
            let height = checked_add(size.h, options.padding, "padded sprite height")?;
            Ok(Dimension::with_id(
                isize::try_from(sprite_index).context("sprite index exceeds isize")?,
                i32::try_from(width).context("sprite width exceeds i32")?,
                i32::try_from(height).context("sprite height exceeds i32")?,
                0,
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    let bin_size = i32::try_from(options.max_size).context("max size exceeds i32")?;
    let bins = pack_bins(&dimensions, bin_size, bin_size, heuristic, optimized)
        .map_err(|error| anyhow!("binpack2d failed to pack sprites: {error}"))?;

    let mut packed = Vec::with_capacity(order.len());
    let mut sheets = Vec::with_capacity(bins.len());
    let mut seen = vec![false; sprites.len()];
    for (sheet_index, bin) in bins.iter().enumerate() {
        let start = packed.len();
        let mut size = Size::default();
        for placement in bin.iter() {
            let sprite_index = usize::try_from(placement.id())
                .context("binpack2d returned a negative sprite index")?;
            let sprite = sprites
                .get(sprite_index)
                .ok_or_else(|| anyhow!("binpack2d returned unknown sprite index {sprite_index}"))?;
            if std::mem::replace(&mut seen[sprite_index], true) {
                bail!("binpack2d packed sprite {:?} more than once", sprite.name);
            }
            let sprite_size = sprite_size(sprite);
            let rect = Rect {
                x: u32::try_from(placement.x()).context("binpack2d returned a negative x")?,
                y: u32::try_from(placement.y()).context("binpack2d returned a negative y")?,
                w: sprite_size.w,
                h: sprite_size.h,
            };
            size.w = size
                .w
                .max(checked_add(rect.x, rect.w, "packed sprite right edge")?);
            size.h = size
                .h
                .max(checked_add(rect.y, rect.h, "packed sprite bottom edge")?);
            packed.push(PackedSprite {
                sprite_index,
                sheet_index,
                rect,
            });
        }
        size.w = size.w.max(1);
        size.h = size.h.max(1);
        sheets.push(Sheet {
            size,
            sprites: (start..packed.len()).collect(),
        });
    }
    if let Some(&missing) = order.iter().find(|&&sprite_index| !seen[sprite_index]) {
        bail!("binpack2d did not pack sprite {:?}", sprites[missing].name);
    }
    Ok(Layout { packed, sheets })
}

fn maxrects_heuristics(value: PackingHeuristic) -> &'static [Heuristic] {
    match value {
        PackingHeuristic::Best => ALL_HEURISTICS,
        PackingHeuristic::ShortSideFit => SHORT_SIDE_FIT,
        PackingHeuristic::LongSideFit => LONG_SIDE_FIT,
        PackingHeuristic::AreaFit => AREA_FIT,
        PackingHeuristic::BottomLeft => BOTTOM_LEFT,
        PackingHeuristic::ContactPoint => CONTACT_POINT,
    }
}

fn validate_sprite_size(sprite: &Sprite, options: &Options) -> Result<()> {
    let size = sprite_size(sprite);
    let padded_w = checked_add(size.w, options.padding, "padded sprite width")?;
    let padded_h = checked_add(size.h, options.padding, "padded sprite height")?;
    if padded_w > options.max_size || padded_h > options.max_size {
        bail!(
            "sprite {:?} ({}x{}) exceeds max sheet size {} with padding {}",
            sprite.name,
            size.w,
            size.h,
            options.max_size,
            options.padding
        );
    }
    Ok(())
}

fn sprite_size(sprite: &Sprite) -> Size {
    Size {
        w: sprite.trimmed.width(),
        h: sprite.trimmed.height(),
    }
}

#[derive(Clone, Copy)]
enum SortOrder {
    MaxSideThenArea,
    AreaThenMaxSide,
}

fn sort_sprites(sprites: &[Sprite], sprite_indices: &[usize], order: SortOrder) -> Vec<usize> {
    let mut indices = sprite_indices.to_vec();
    indices.sort_by(|&a, &b| compare_sprites(&sprites[a], &sprites[b], order));
    indices
}

fn compare_sprites(a: &Sprite, b: &Sprite, order: SortOrder) -> Ordering {
    let a_size = sprite_size(a);
    let b_size = sprite_size(b);
    let a_area = u64::from(a_size.w) * u64::from(a_size.h);
    let b_area = u64::from(b_size.w) * u64::from(b_size.h);
    let a_max = a_size.w.max(a_size.h);
    let b_max = b_size.w.max(b_size.h);
    let dimensions = match order {
        SortOrder::MaxSideThenArea => b_max.cmp(&a_max).then_with(|| b_area.cmp(&a_area)),
        SortOrder::AreaThenMaxSide => b_area.cmp(&a_area).then_with(|| b_max.cmp(&a_max)),
    };
    dimensions.then_with(|| a.name.cmp(&b.name))
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct PackingScore {
    sheet_count: usize,
    total_area: u64,
    max_sheet_area: u64,
}

fn score_packing(sheets: &[Sheet]) -> Result<PackingScore> {
    let mut total_area = 0_u64;
    let mut max_sheet_area = 0_u64;
    for sheet in sheets {
        let area = u64::from(sheet.size.w)
            .checked_mul(u64::from(sheet.size.h))
            .ok_or_else(|| anyhow!("sheet area overflows u64"))?;
        total_area = total_area
            .checked_add(area)
            .ok_or_else(|| anyhow!("total sheet area overflows u64"))?;
        max_sheet_area = max_sheet_area.max(area);
    }
    Ok(PackingScore {
        sheet_count: sheets.len(),
        total_area,
        max_sheet_area,
    })
}

fn checked_add(a: u32, b: u32, label: &str) -> Result<u32> {
    a.checked_add(b)
        .ok_or_else(|| anyhow!("{label} overflows u32"))
}

#[cfg(test)]
mod tests {
    use image::RgbaImage;

    use super::*;

    fn sprite(name: &str, w: u32, h: u32) -> Sprite {
        Sprite {
            name: name.to_owned(),
            full_size: Size { w, h },
            trimmed: RgbaImage::new(w, h),
            trim_bounds: Rect { x: 0, y: 0, w, h },
            was_trimmed: false,
            hash: [0; 16],
        }
    }

    fn pack_all(sprites: &[Sprite], options: &Options) -> Result<(Vec<PackedSprite>, Vec<Sheet>)> {
        let indices: Vec<_> = (0..sprites.len()).collect();
        pack_sprites(sprites, &indices, options, None)
    }

    #[test]
    fn produces_valid_single_sheet_packing() {
        let sprites = [
            sprite("strip", 4, 1),
            sprite("square", 2, 2),
            sprite("bar", 2, 1),
        ];
        let options = Options {
            max_size: 4,
            padding: 0,
            ..Options::default()
        };
        let (packed, sheets) = pack_all(&sprites, &options).unwrap();

        assert_eq!(sheets.len(), 1);
        assert_eq!(packed.len(), sprites.len());
        for (i, a) in packed.iter().enumerate() {
            assert!(a.rect.right().unwrap() <= sheets[a.sheet_index].size.w);
            assert!(a.rect.bottom().unwrap() <= sheets[a.sheet_index].size.h);
            for b in &packed[i + 1..] {
                if a.sheet_index == b.sheet_index {
                    assert!(
                        a.rect.right().unwrap() <= b.rect.x
                            || b.rect.right().unwrap() <= a.rect.x
                            || a.rect.bottom().unwrap() <= b.rect.y
                            || b.rect.bottom().unwrap() <= a.rect.y
                    );
                }
            }
        }
    }

    #[test]
    fn candidate_count_matches_progress_for_each_heuristic() {
        let sprites = [sprite("one", 2, 2), sprite("two", 1, 1)];
        for heuristic in [
            PackingHeuristic::Best,
            PackingHeuristic::ShortSideFit,
            PackingHeuristic::LongSideFit,
            PackingHeuristic::AreaFit,
            PackingHeuristic::BottomLeft,
            PackingHeuristic::ContactPoint,
        ] {
            let options = Options {
                heuristic,
                ..Options::default()
            };
            let progress = indicatif::ProgressBar::hidden();
            pack_sprites(&sprites, &[0, 1], &options, Some(&progress)).unwrap();
            assert_eq!(
                progress.position(),
                candidate_count(&options) as u64,
                "{heuristic}"
            );
        }
    }

    #[test]
    fn accepts_all_heuristics() {
        let sprites = [sprite("first", 4, 4), sprite("second", 3, 3)];
        for heuristic in [
            PackingHeuristic::Best,
            PackingHeuristic::ShortSideFit,
            PackingHeuristic::LongSideFit,
            PackingHeuristic::AreaFit,
            PackingHeuristic::BottomLeft,
            PackingHeuristic::ContactPoint,
        ] {
            let options = Options {
                heuristic,
                ..Options::default()
            };
            assert!(pack_all(&sprites, &options).is_ok(), "{heuristic}");
        }
    }

    #[test]
    fn every_heuristic_is_deterministic_and_produces_valid_multi_sheet_geometry() {
        let sprites = [
            sprite("wide-a", 4, 2),
            sprite("square", 3, 3),
            sprite("wide-b", 4, 2),
            sprite("small", 2, 2),
        ];
        for heuristic in [
            PackingHeuristic::ShortSideFit,
            PackingHeuristic::LongSideFit,
            PackingHeuristic::AreaFit,
            PackingHeuristic::BottomLeft,
            PackingHeuristic::ContactPoint,
        ] {
            let options = Options {
                max_size: 4,
                padding: 0,
                heuristic,
                ..Options::default()
            };
            let first = pack_all(&sprites, &options).unwrap();
            let second = pack_all(&sprites, &options).unwrap();
            assert_eq!(first, second, "{heuristic} was not deterministic");

            let (packed, sheets) = first;
            assert!(sheets.len() >= 2, "{heuristic}");
            let mut indices: Vec<_> = packed.iter().map(|item| item.sprite_index).collect();
            indices.sort_unstable();
            assert_eq!(indices, vec![0, 1, 2, 3], "{heuristic}");
            for (index, a) in packed.iter().enumerate() {
                assert!(a.rect.right().unwrap() <= sheets[a.sheet_index].size.w);
                assert!(a.rect.bottom().unwrap() <= sheets[a.sheet_index].size.h);
                for b in &packed[index + 1..] {
                    if a.sheet_index == b.sheet_index {
                        assert!(
                            a.rect.right().unwrap() <= b.rect.x
                                || b.rect.right().unwrap() <= a.rect.x
                                || a.rect.bottom().unwrap() <= b.rect.y
                                || b.rect.bottom().unwrap() <= a.rect.y,
                            "{heuristic} produced overlapping rectangles"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn ties_are_resolved_by_sprite_name() {
        let sprites = [sprite("z", 2, 2), sprite("a", 2, 2)];
        let options = Options {
            max_size: 2,
            padding: 0,
            ..Options::default()
        };
        let (packed, _) = pack_all(&sprites, &options).unwrap();

        assert_eq!(sprites[packed[0].sprite_index].name, "a");
    }

    #[test]
    fn empty_input_produces_unit_sheet() {
        let (packed, sheets) = pack_all(&[], &Options::default()).unwrap();
        assert!(packed.is_empty());
        assert_eq!(sheets.len(), 1);
        assert_eq!(sheets[0].size, Size { w: 1, h: 1 });
        assert!(sheets[0].sprites.is_empty());
    }

    #[test]
    fn padding_can_make_sprite_too_large() {
        let sprites = [sprite("large", 10, 10)];
        let options = Options {
            max_size: 10,
            padding: 1,
            ..Options::default()
        };
        let error = pack_all(&sprites, &options).unwrap_err();
        assert!(error.to_string().contains("exceeds max sheet size"));
    }

    #[test]
    fn padding_is_applied_only_to_right_and_bottom() {
        let sprites = [sprite("first", 2, 2), sprite("second", 2, 2)];
        let options = Options {
            max_size: 6,
            padding: 1,
            ..Options::default()
        };
        let (packed, sheets) = pack_all(&sprites, &options).unwrap();

        assert_eq!(packed.len(), 2);
        assert_eq!(sheets.len(), 1);
        assert!(
            packed
                .iter()
                .any(|sprite| sprite.rect.x == 0 && sprite.rect.y == 0)
        );
        let a = &packed[0].rect;
        let b = &packed[1].rect;
        assert!(
            a.right().unwrap() < b.x
                || b.right().unwrap() < a.x
                || a.bottom().unwrap() < b.y
                || b.bottom().unwrap() < a.y
        );
    }
}
