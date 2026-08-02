use std::{fs, path::Path, process::Command};

use assert_cmd::cargo::cargo_bin;
use image::RgbaImage;

#[test]
fn packs_and_unpacks_winter_birds_pixel_exactly() {
    let work = tempfile::tempdir().unwrap();
    let atlas_dir = work.path().join("atlas");
    let unpacked_dir = work.path().join("unpacked");
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("e2e/winter-birds");

    command()
        .args(["pack"])
        .arg(&fixtures)
        .args(["--output"])
        .arg(&atlas_dir)
        .args([
            "--name",
            "winter-birds",
            "--maxsize",
            "64",
            "--padding",
            "1",
        ])
        .status()
        .unwrap()
        .success()
        .then_some(())
        .expect("pack command failed");

    let atlas = atlas_dir.join("winter-birds.json");
    assert!(atlas.is_file());
    let manifest: serde_json::Value = serde_json::from_slice(&fs::read(&atlas).unwrap()).unwrap();
    let sheet = manifest["textures"][0]["image"].as_str().unwrap();
    assert!(atlas_dir.join(sheet).is_file());

    command()
        .args(["unpack"])
        .arg(&atlas)
        .args(["--output"])
        .arg(&unpacked_dir)
        .args(["--workers", "2", "--no-progress"])
        .status()
        .unwrap()
        .success()
        .then_some(())
        .expect("unpack command failed");

    for entry in fs::read_dir(&fixtures).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|value| value.to_str()) != Some("png") {
            continue;
        }
        let expected = image::open(&path).unwrap().into_rgba8();
        let actual = image::open(unpacked_dir.join(path.file_name().unwrap()))
            .unwrap()
            .into_rgba8();
        assert_images_equal(
            path.file_name().unwrap().to_string_lossy().as_ref(),
            &actual,
            &expected,
        );
    }
}

#[test]
fn names_multiple_sheets_sequentially() {
    let work = tempfile::tempdir().unwrap();
    let input = work.path().join("input");
    let output = work.path().join("output");
    fs::create_dir(&input).unwrap();
    for (name, color) in [("a.png", 10), ("b.png", 20)] {
        image::RgbaImage::from_pixel(8, 8, image::Rgba([color, 0, 0, 255]))
            .save(input.join(name))
            .unwrap();
    }
    let result = command()
        .arg("pack")
        .arg(&input)
        .arg("-o")
        .arg(&output)
        .args(["-n", "winter-birds", "-m", "8", "-p", "0", "--no-progress"])
        .status()
        .unwrap();
    assert!(result.success());
    let atlas: serde_json::Value =
        serde_json::from_slice(&fs::read(output.join("winter-birds.json")).unwrap()).unwrap();
    let textures = atlas["textures"].as_array().unwrap();
    assert_eq!(textures.len(), 2);
    for (index, texture) in textures.iter().enumerate() {
        let expected = format!("winter-birds-{index}.webp");
        assert_eq!(texture["image"].as_str(), Some(expected.as_str()));
        assert!(output.join(expected).is_file());
    }
}

fn command() -> Command {
    Command::new(cargo_bin("phex"))
}

fn assert_images_equal(name: &str, actual: &RgbaImage, expected: &RgbaImage) {
    assert_eq!(
        actual.dimensions(),
        expected.dimensions(),
        "{name} dimensions"
    );
    assert_eq!(actual.as_raw(), expected.as_raw(), "{name} pixels");
}
