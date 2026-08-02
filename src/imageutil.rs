use md5::{Digest, Md5};
use std::{
    fs::File,
    io::{BufReader, Read, Seek, SeekFrom},
    path::Path,
};

use anyhow::{Context, Result, bail};
use image::{ImageFormat, ImageReader, RgbaImage};

const SUPPORTED_FORMATS: [ImageFormat; 6] = [
    ImageFormat::Gif,
    ImageFormat::Jpeg,
    ImageFormat::Png,
    ImageFormat::Bmp,
    ImageFormat::Tiff,
    ImageFormat::WebP,
];

pub(crate) fn detected_format(bytes: &[u8]) -> Option<ImageFormat> {
    image::guess_format(bytes)
        .ok()
        .filter(|format| SUPPORTED_FORMATS.contains(format))
}

pub(crate) fn decode_path(path: &Path) -> Result<RgbaImage> {
    let file =
        File::open(path).with_context(|| format!("failed to open image {}", path.display()))?;
    let mut input = BufReader::new(file);
    let mut header = [0; 32];
    let count = input
        .read(&mut header)
        .with_context(|| format!("failed to inspect {}", path.display()))?;
    let format = detected_format(&header[..count])
        .ok_or_else(|| anyhow::anyhow!("unsupported image format: {}", path.display()))?;
    input.seek(SeekFrom::Start(0))?;
    let mut reader = ImageReader::with_format(input, format);
    reader.no_limits();
    let image = reader
        .decode()
        .with_context(|| format!("failed to decode {}", path.display()))?;
    validate_dimensions(image.width(), image.height(), "image")?;
    Ok(image.into_rgba8())
}

pub(crate) fn validate_dimensions(width: u32, height: u32, label: &str) -> Result<()> {
    if width == 0 || height == 0 {
        bail!("{label} has zero width or height");
    }
    let bytes = u64::from(width) * u64::from(height);
    if bytes > (isize::MAX as u64) / 4 {
        bail!("{label} is too large for this platform");
    }
    Ok(())
}

pub(crate) fn hash_image(image: &RgbaImage) -> [u8; 16] {
    let mut hasher = Md5::new();
    hasher.update(u64::from(image.width()).to_le_bytes());
    hasher.update(u64::from(image.height()).to_le_bytes());
    hasher.update(image.as_raw());
    hasher.finalize().into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::RgbaImage;

    #[test]
    fn accepts_dimensions_above_the_old_pixel_limit() {
        assert!(validate_dimensions(4097, 4096, "image").is_ok());
        assert!(validate_dimensions(0, 1, "image").is_err());
    }

    #[test]
    fn reads_large_encoded_files_without_a_size_limit() {
        let file = tempfile::NamedTempFile::new().unwrap();
        RgbaImage::new(1, 1)
            .save_with_format(file.path(), ImageFormat::Png)
            .unwrap();
        file.as_file().set_len(128 * 1024 * 1024 + 1).unwrap();
        assert_eq!(decode_path(file.path()).unwrap().dimensions(), (1, 1));
    }
}
