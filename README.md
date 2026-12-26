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

Download a release binary, or build from source with Rust 1.101.0 or newer:

```bash
git clone https://github.com/evaneliasyoung/phex.git
cd phex
cargo build --release
```

The executable is written to `target/release/phex` (`phex.exe` on Windows). To install from the repository:

```bash
cargo install --path .
```

Release binaries for macOS and Linux may need executable permission after downloading: `chmod +x phex`.

## Usage

Create an atlas from a directory of images:

```bash
phex pack <input-dir> -o <out-dir>
```

Extract frames from an atlas:

```bash
phex unpack <atlas.json> -o <out-dir>
```

### Pack Flags

| Flag                   | Description                                                                              | Default    |
| ---------------------- | ---------------------------------------------------------------------------------------- | ---------- |
| `-o, --output <dir>`   | Output directory                                                                         | `./output` |
| `-n, --name <base>`    | Atlas and sheet base name                                                                | `atlas`    |
| `-m, --maxsize <size>` | Maximum square sheet size, up to 16384                                                   | `2048`     |
| `-p, --padding <px>`   | Padding between sprites                                                                  | `1`        |
| `--no-trim`            | Keep transparent borders                                                                 | disabled   |
| `--trim-threshold <n>` | Minimum visible alpha from 1 to 255                                                      | `1`        |
| `--no-dedupe`          | Keep identical sprites separate                                                          | disabled   |
| `--no-progress`        | Disable TTY progress bars                                                                | disabled   |
| `--heuristic <name>`   | `best`, `short-side-fit`, `long-side-fit`, `area-fit`, `bottom-left`, or `contact-point` | `best`     |

### Unpack Flags

| Flag                  | Description               | Default                               |
| --------------------- | ------------------------- | ------------------------------------- |
| `-o, --output <dir>`  | Output directory          | directory beside the atlas            |
| `-w, --workers <num>` | Concurrent workers        | twice available parallelism, up to 32 |
| `--no-progress`       | Disable TTY progress bars | disabled                              |

## Compatibility And Safety

- Generated frame names use `/` separators and omit their original extension.
- Unpacked frames are always PNG files.
- Rotated atlas frames are not supported.
- Frame, texture, and atlas names must be portable across Windows, macOS, and Linux.
- The pack output directory must be outside the input tree to prevent source-file overwrite and recursive ingestion.
- Absolute paths, parent traversal, reserved Windows names, duplicate outputs, invalid geometry, and dimensions that cannot fit in the platform address space are rejected. Large inputs require sufficient available memory.
- Sheets are named `<name>-0.webp`, `<name>-1.webp`, and so on. Files are staged before replacement, but replacing an existing atlas is not atomic: an interruption can leave its JSON and sheets out of sync. After publication, obsolete numbered sheets for the same atlas are removed.

Encoded WebP bytes and valid sprite placement may change between versions. The supported compatibility contract is the CLI, atlas JSON name, Phaser schema, and reconstructed RGBA pixels.

## Development

```bash
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets --locked
```

The test matrix runs on Windows, macOS, and Linux and includes pixel-exact end-to-end round trips.
