mod layout;
mod sprite;
mod writer;

use std::fmt;

use clap::{Args, ValueEnum};

use layout::{PackedSprite, Sheet};
use sprite::Sprite;

pub(crate) use sprite::load_images;
pub(crate) use writer::save_atlas;

use anyhow::{Result, bail};

const DEFAULT_MAX_SIZE: u32 = 2_048;
const MAX_SIZE: u32 = 16_384;
const DEFAULT_PADDING: u32 = 1;
const DEFAULT_TRIM_THRESHOLD: u8 = 1;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, ValueEnum)]
pub(crate) enum PackingHeuristic {
    #[default]
    Best,
    ShortSideFit,
    LongSideFit,
    AreaFit,
    BottomLeft,
    ContactPoint,
}

impl fmt::Display for PackingHeuristic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(
            self.to_possible_value()
                .expect("packing heuristic variants have Clap values")
                .get_name(),
        )
    }
}

#[derive(Args, Clone, Copy, Debug)]
pub(crate) struct Options {
    /// Maximum width/height of output sheets
    #[arg(short = 'm', long = "maxsize", default_value_t = DEFAULT_MAX_SIZE)]
    pub(crate) max_size: u32,

    /// Padding pixels between sprites in the sheet
    #[arg(short = 'p', long = "padding", default_value_t = DEFAULT_PADDING)]
    pub(crate) padding: u32,

    /// Keep transparent borders around sprites
    #[arg(long = "no-trim", action = clap::ArgAction::SetFalse)]
    pub(crate) trim: bool,

    /// Alpha threshold for trimming (1-255)
    #[arg(long, default_value_t = DEFAULT_TRIM_THRESHOLD)]
    pub(crate) trim_threshold: u8,

    /// Keep identical sprites as separate frames
    #[arg(long = "no-dedupe", action = clap::ArgAction::SetFalse)]
    pub(crate) dedupe: bool,

    /// Packing heuristic
    #[arg(long, value_enum, default_value_t)]
    pub(crate) heuristic: PackingHeuristic,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            max_size: DEFAULT_MAX_SIZE,
            padding: DEFAULT_PADDING,
            trim: true,
            trim_threshold: DEFAULT_TRIM_THRESHOLD,
            dedupe: true,
            heuristic: PackingHeuristic::default(),
        }
    }
}

#[derive(Debug)]
pub(crate) struct Packing {
    sprites: Vec<Sprite>,
    aliases: Vec<usize>,
    packed: Vec<PackedSprite>,
    sheets: Vec<Sheet>,
}

impl Packing {
    pub(crate) fn sprite_count(&self) -> usize {
        self.sprites.len()
    }

    pub(crate) fn sheet_count(&self) -> usize {
        self.sheets.len()
    }
}

pub(crate) fn pack(
    sprites: Vec<Sprite>,
    options: &Options,
    progress: Option<&indicatif::ProgressBar>,
) -> Result<Packing> {
    options.validate()?;
    let canonical = sprite::canonicalize(&sprites, options.dedupe);
    let (packed, sheets) = layout::pack_sprites(&sprites, &canonical.indices, options, progress)?;
    Ok(Packing {
        sprites,
        aliases: canonical.aliases,
        packed,
        sheets,
    })
}

impl Options {
    pub(crate) fn validate(&self) -> Result<()> {
        if self.max_size == 0 || self.max_size > MAX_SIZE {
            bail!("max size must be between 1 and {MAX_SIZE}");
        }
        if self.padding >= self.max_size {
            bail!("padding must be smaller than max size");
        }
        if self.trim_threshold == 0 {
            bail!("trim threshold must be between 1 and 255");
        }
        Ok(())
    }
}

pub(crate) fn candidate_count(options: &Options) -> usize {
    layout::candidate_count(options)
}
