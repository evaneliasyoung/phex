# phex

**Phex - Phaser Texture Manager.** A cross-platform Rust CLI that packs images into Phaser 3 multi-atlases and unpacks atlases into individual frames.

## Features

- Packs GIF, JPEG, PNG, BMP, TIFF, and WebP images.
- Writes lossless WebP sheets and Phaser 3 multi-atlas JSON.
- Trims transparent borders and deduplicates identical frames.
- Uses `binpack2d` MaxRects packing with five selectable heuristics.
- Unpacks frames concurrently while preserving subdirectories.
- Runs natively on Windows, macOS, and Linux.

## Installation

For a Rust release, download the binary for your operating system and architecture. On macOS or Linux, use `chmod +x` on the downloaded file if it needs execute permission.

To build the Rust development version from source, check out `dev`. The v0.3.0 tag contains the Go version. The Rust checkout pins Rust 1.101.0 in `rust-toolchain.toml`.

```bash
git clone --branch dev https://github.com/evaneliasyoung/phex.git
cd phex
cargo build --release --locked
```

The default build output is `target/release/phex` (`phex.exe` on Windows). To install from the checkout, run:

```bash
cargo install --path . --locked
```

## Usage

Create an atlas from a directory of images. With the default base name, this writes `atlas.json` and one or more numbered WebP sheets into the output directory.

```bash
phex pack sprites -o build/atlases
```

Extract frames into `build/atlases/atlas/`. Pass `-o <dir>` to choose a different destination. From the atlas directory, you can run `phex unpack atlas.json`.

```bash
phex unpack build/atlases/atlas.json
```

### Pack Flags

| Flag                   | Description                                                                                                                                | Default               |
| ---------------------- | ------------------------------------------------------------------------------------------------------------------------------------------ | --------------------- |
| `-o, --output <dir>`   | Output directory                                                                                                                           | `./output`            |
| `-n, --name <base>`    | Atlas and sheet base name                                                                                                                  | `atlas`               |
| `-m, --maxsize <size>` | Maximum sheet width and height, each up to 16,384 pixels                                                                                   | `2048`                |
| `-p, --padding <px>`   | Padding between sprites. Must be smaller than `--maxsize`.                                                                                 | `1`                   |
| `--no-trim`            | Keep transparent borders                                                                                                                   | Trimming enabled      |
| `--trim-threshold <n>` | Minimum alpha that counts toward the trim bounds, from 1 to 255                                                                            | `1`                   |
| `--no-dedupe`          | Give each frame its own space on a sheet, even when its pixels match another frame                                                         | Deduplication enabled |
| `--no-progress`        | Suppress terminal progress bars                                                                                                            | Automatic             |
| `--heuristic <name>`   | `best` tries all five heuristics. Choose `short-side-fit`, `long-side-fit`, `area-fit`, `bottom-left`, or `contact-point` to try just one. | `best`                |

### Unpack Flags

| Flag                  | Description                                                                                   | Default                                                       |
| --------------------- | --------------------------------------------------------------------------------------------- | ------------------------------------------------------------- |
| `-o, --output <dir>`  | Output directory                                                                              | A sibling directory named after the JSON file without `.json` |
| `-w, --workers <num>` | Requested worker count, from 1 to 256. Frame count and frame size can reduce the number used. | Twice the available parallelism, capped at 32                 |
| `--no-progress`       | Suppress terminal progress bars                                                               | Automatic                                                     |

## Compatibility And Safety

- Packing reads one image per file. It skips symbolic links inside the input tree. The pack output directory must be outside that tree.
- Generated frame names use paths relative to the input directory, with `/` separators and without the original extension. Frame names must be unique after Unicode normalization and lowercasing.
- Unpacking expects Phaser 3 multi-atlas JSON with a `textures` array, reachable image files relative to the JSON directory, and non-rotated frames. It writes PNGs at the original frame dimensions and preserves frame subdirectories.
- Paths inside atlas files must be relative and use `/` separators. Phex rejects parent traversal, reserved Windows names, and invalid frame geometry. Absolute paths are valid as CLI arguments. Large images and batches require sufficient available memory.
- Sheets are named `<name>-0.webp`, `<name>-1.webp`, and so on. Phex replaces the sheets before the JSON, so a failed or interrupted update can leave the files out of sync. Once the new atlas is published, Phex removes obsolete numbered sheets with the same base name.
- On Unix, new JSON, WebP, and PNG files respect the process umask. Replacing a regular file preserves its Unix mode bits.

Phex packs decoded 8-bit RGBA pixels into lossless WebP. Unpacking fills areas discarded by trimming with transparent black. Use `--no-trim` when you need to preserve the RGB values of fully transparent border pixels. WebP bytes and sprite placement can change between versions.

## Development

```bash
cargo fmt --check
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo test --all-targets --locked
```

CI is configured to test on Windows, macOS, and Linux, including pixel-exact end-to-end round trips.
