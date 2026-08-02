use std::{fs::File, io::BufWriter, path::Path, process::Command};

use assert_cmd::cargo::cargo_bin;
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};

#[test]
fn round_trips_every_supported_input_format() {
    let work = tempfile::tempdir().unwrap();
    let input = work.path().join("input");
    let atlas = work.path().join("atlas");
    let output = work.path().join("output");
    std::fs::create_dir(&input).unwrap();

    let mut source = RgbaImage::new(3, 2);
    for (x, y, pixel) in source.enumerate_pixels_mut() {
        *pixel = Rgba([
            (x * 70 + y * 10) as u8,
            (y * 90 + 20) as u8,
            (x * 20 + 30) as u8,
            if x == 0 { 0 } else { 255 },
        ]);
    }
    let formats = [
        ("gif", ImageFormat::Gif),
        ("jpg", ImageFormat::Jpeg),
        ("png", ImageFormat::Png),
        ("bmp", ImageFormat::Bmp),
        ("tiff", ImageFormat::Tiff),
        ("webp", ImageFormat::WebP),
    ];
    for (index, (extension, format)) in formats.iter().enumerate() {
        let path = input.join(format!("image-{index}.{extension}"));
        let writer = BufWriter::new(File::create(path).unwrap());
        DynamicImage::ImageRgba8(source.clone())
            .write_to(writer, *format)
            .unwrap();
    }

    assert!(
        Command::new(cargo_bin("phex"))
            .arg("pack")
            .arg(&input)
            .arg("--output")
            .arg(&atlas)
            .arg("--no-trim")
            .status()
            .unwrap()
            .success()
    );
    assert!(
        Command::new(cargo_bin("phex"))
            .arg("unpack")
            .arg(atlas.join("atlas.json"))
            .arg("--output")
            .arg(&output)
            .arg("--no-progress")
            .status()
            .unwrap()
            .success()
    );

    for (index, (extension, _)) in formats.iter().enumerate() {
        let input_path = input.join(format!("image-{index}.{extension}"));
        let output_path = output.join(format!("image-{index}.png"));
        assert_same_pixels(&input_path, &output_path);
    }
}

fn assert_same_pixels(expected: &Path, actual: &Path) {
    let expected = image::open(expected).unwrap().into_rgba8();
    let actual = image::open(actual).unwrap().into_rgba8();
    assert_eq!(actual.dimensions(), expected.dimensions());
    assert_eq!(actual.as_raw(), expected.as_raw());
}
