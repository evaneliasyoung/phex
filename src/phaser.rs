use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Size {
    pub(crate) w: u32,
    pub(crate) h: u32,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Rect {
    pub(crate) w: u32,
    pub(crate) h: u32,
    pub(crate) x: u32,
    pub(crate) y: u32,
}

impl Rect {
    pub(crate) fn right(self) -> Option<u32> {
        self.x.checked_add(self.w)
    }

    pub(crate) fn bottom(self) -> Option<u32> {
        self.y.checked_add(self.h)
    }

    pub(crate) fn validate_within(self, size: Size, label: &str) -> Result<()> {
        if self.w == 0 || self.h == 0 {
            bail!("{label} has zero width or height");
        }
        let right = self
            .right()
            .ok_or_else(|| anyhow::anyhow!("{label} x coordinate overflows"))?;
        let bottom = self
            .bottom()
            .ok_or_else(|| anyhow::anyhow!("{label} y coordinate overflows"))?;
        if right > size.w || bottom > size.h {
            bail!(
                "{label} ({},{},{}x{}) exceeds {}x{} bounds",
                self.x,
                self.y,
                self.w,
                self.h,
                size.w,
                size.h
            );
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Frame {
    pub(crate) filename: String,
    pub(crate) frame: Rect,
    pub(crate) rotated: bool,
    pub(crate) source_size: Size,
    pub(crate) sprite_source_size: Rect,
    pub(crate) trimmed: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct Texture {
    pub(crate) format: String,
    pub(crate) frames: Vec<Frame>,
    pub(crate) image: String,
    pub(crate) scale: f64,
    pub(crate) size: Size,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub(crate) struct Atlas {
    pub(crate) meta: std::collections::BTreeMap<String, String>,
    pub(crate) textures: Vec<Texture>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_negative_geometry() {
        let json = r#"{"w":1,"h":1,"x":-1,"y":0}"#;
        assert!(serde_json::from_str::<Rect>(json).is_err());
    }

    #[test]
    fn validates_checked_rectangle_edges() {
        let rect = Rect {
            x: 3,
            y: 2,
            w: 2,
            h: 2,
        };
        assert!(rect.validate_within(Size { w: 5, h: 4 }, "frame").is_ok());
        assert!(rect.validate_within(Size { w: 4, h: 4 }, "frame").is_err());
    }
}
