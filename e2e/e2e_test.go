package e2e

import (
	"image"
	"image/color"
	_ "image/png"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"sort"
	"strings"
	"testing"
)

func TestPackAndUnpackWinterBirds(t *testing.T) {
	repoRoot := filepath.Dir(mustAbs(t, "."))
	fixtureDir := filepath.Join(repoRoot, "e2e", "winter-birds")
	workDir := t.TempDir()
	bin := filepath.Join(workDir, "phex"+executableSuffix())
	atlasDir := filepath.Join(workDir, "atlas")
	unpackedDir := filepath.Join(workDir, "unpacked")

	build := exec.Command("go", "build", "-o", bin, ".")
	build.Dir = repoRoot
	if output, err := build.CombinedOutput(); err != nil {
		t.Fatalf("failed to build phex: %v\n%s", err, output)
	}

	run(t, bin, "pack", fixtureDir, "--output", atlasDir, "--name", "winter-birds", "--maxsize", "64", "--padding", "1")

	atlasPath := filepath.Join(atlasDir, "winter-birds.json")
	assertFile(t, atlasPath)
	assertFile(t, filepath.Join(atlasDir, "winter-birds-0.webp"))

	run(t, bin, "unpack", atlasPath, "--output", unpackedDir, "--workers", "2", "--no-progress")

	sources, err := filepath.Glob(filepath.Join(fixtureDir, "*.png"))
	if err != nil {
		t.Fatalf("failed to list fixture images: %v", err)
	}
	sort.Strings(sources)
	if len(sources) == 0 {
		t.Fatal("expected winter-birds fixtures")
	}

	for _, source := range sources {
		name := filepath.Base(source)
		assertImagesEqual(t, source, filepath.Join(unpackedDir, name))
	}
}

func executableSuffix() string {
	if runtime.GOOS == "windows" {
		return ".exe"
	}
	return ""
}

func run(t *testing.T, bin string, args ...string) {
	t.Helper()
	cmd := exec.Command(bin, args...)
	if output, err := cmd.CombinedOutput(); err != nil {
		t.Fatalf("phex %s failed: %v\n%s", strings.Join(args, " "), err, output)
	}
}

func assertFile(t *testing.T, path string) {
	t.Helper()
	if _, err := os.Stat(path); err != nil {
		t.Fatalf("expected %s: %v", path, err)
	}
}

func assertImagesEqual(t *testing.T, sourcePath, gotPath string) {
	t.Helper()
	source := decodeImage(t, sourcePath)
	got := decodeImage(t, gotPath)

	if source.Bounds() != got.Bounds() {
		t.Fatalf("bounds for %s: got %v, want %v", filepath.Base(sourcePath), got.Bounds(), source.Bounds())
	}

	for y := source.Bounds().Min.Y; y < source.Bounds().Max.Y; y++ {
		for x := source.Bounds().Min.X; x < source.Bounds().Max.X; x++ {
			wantPixel := color.NRGBAModel.Convert(source.At(x, y)).(color.NRGBA)
			gotPixel := color.NRGBAModel.Convert(got.At(x, y)).(color.NRGBA)
			if gotPixel != wantPixel {
				t.Fatalf("pixel for %s at %d,%d: got %#v, want %#v", filepath.Base(sourcePath), x, y, gotPixel, wantPixel)
			}
		}
	}
}

func decodeImage(t *testing.T, path string) image.Image {
	t.Helper()
	f, err := os.Open(path)
	if err != nil {
		t.Fatalf("failed to open %s: %v", path, err)
	}
	defer func() { _ = f.Close() }()

	img, _, err := image.Decode(f)
	if err != nil {
		t.Fatalf("failed to decode %s: %v", path, err)
	}
	return img
}

func mustAbs(t *testing.T, path string) string {
	t.Helper()
	abs, err := filepath.Abs(path)
	if err != nil {
		t.Fatalf("failed to resolve %s: %v", path, err)
	}
	return abs
}
