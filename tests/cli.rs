use std::{fs, process::Command};

use assert_cmd::{assert::OutputAssertExt, cargo::cargo_bin};
use predicates::prelude::*;

#[test]
fn reports_version_at_each_detail_level() {
    let version = env!("CARGO_PKG_VERSION");
    command().arg("-v").assert().success().stdout(version);
    command().arg("-vv").assert().success().stdout(
        predicate::str::starts_with(format!("{version}-"))
            .and(predicate::str::contains(std::env::consts::OS)),
    );
    command()
        .arg("-vvv")
        .assert()
        .success()
        .stdout(predicate::str::ends_with(std::env::consts::ARCH));
}

#[test]
fn rejects_nonportable_atlas_names_and_invalid_options() {
    let input = tempfile::tempdir().unwrap();
    command()
        .args(["pack"])
        .arg(input.path())
        .args(["--name", "../escape"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("invalid atlas name"));

    command()
        .args(["pack"])
        .arg(input.path())
        .args(["--maxsize", "0"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("max size"));

    command()
        .args(["pack"])
        .arg(input.path())
        .args(["--heuristic", "unknown"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("invalid value"));
}

#[test]
fn rejects_output_inside_the_input_tree() {
    let input = tempfile::tempdir().unwrap();
    command()
        .args(["pack"])
        .arg(input.path())
        .arg("--output")
        .arg(input.path().join("generated"))
        .assert()
        .failure()
        .stderr(predicate::str::contains("must not be the input directory"));
}

#[cfg(unix)]
#[test]
fn rejects_symlink_parent_output_that_resolves_to_input() {
    use std::os::unix::fs::symlink;

    let work = tempfile::tempdir().unwrap();
    let input = work.path().join("input");
    let child = input.join("child");
    let link = work.path().join("link");
    fs::create_dir_all(&child).unwrap();
    symlink(&child, &link).unwrap();

    command()
        .args(["pack"])
        .arg(&input)
        .arg("--output")
        .arg(link.join(".."))
        .assert()
        .failure()
        .stderr(predicate::str::contains("must not be the input directory"));
}

#[test]
fn rejects_atlas_path_traversal() {
    let work = tempfile::tempdir().unwrap();
    let atlas = work.path().join("atlas.json");
    fs::write(
        &atlas,
        r#"{"meta":{},"textures":[{"format":"RGBA8888","frames":[],"image":"../sheet.webp","scale":1,"size":{"w":1,"h":1}}]}"#,
    )
    .unwrap();

    command()
        .args(["unpack"])
        .arg(atlas)
        .arg("--no-progress")
        .assert()
        .failure()
        .stderr(predicate::str::contains("invalid image name"));
}

#[test]
fn unpacks_bare_atlas_filename_into_default_directory() {
    let work = tempfile::tempdir().unwrap();
    let input = work.path().join("input");
    fs::create_dir(&input).unwrap();
    let sprite = image::RgbaImage::from_pixel(1, 1, image::Rgba([1, 2, 3, 255]));
    sprite.save(input.join("sprite.png")).unwrap();

    command()
        .current_dir(work.path())
        .args(["pack", "input", "-o", "."])
        .assert()
        .success();

    command()
        .current_dir(work.path())
        .args(["unpack", "atlas.json"])
        .assert()
        .success();

    let extracted = image::open(work.path().join("atlas/sprite.png"))
        .unwrap()
        .into_rgba8();
    assert_eq!(extracted, sprite);
}

#[test]
fn pack_without_progress_prints_a_single_completion_summary() {
    let work = tempfile::tempdir().unwrap();
    let input = work.path().join("input");
    let output = work.path().join("output");
    fs::create_dir(&input).unwrap();
    image::RgbaImage::from_pixel(1, 1, image::Rgba([1, 2, 3, 255]))
        .save(input.join("sprite.png"))
        .unwrap();
    let result = command()
        .arg("pack")
        .arg(&input)
        .arg("-o")
        .arg(&output)
        .arg("--no-progress")
        .output()
        .unwrap();
    assert!(result.status.success());
    let stdout = String::from_utf8(result.stdout).unwrap();
    assert_eq!(stdout.lines().count(), 1);
    assert!(stdout.contains("Packed 1 sprite into 1 sheet"));
}

fn command() -> Command {
    Command::new(cargo_bin("phex"))
}
