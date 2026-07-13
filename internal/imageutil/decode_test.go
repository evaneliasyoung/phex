package imageutil_test

import (
	"bytes"
	"image"
	"image/color"
	"image/png"
	"testing"

	"github.com/evaneliasyoung/phex/internal/imageutil"
	"github.com/gen2brain/webp"
)

func TestDecodeWebPPreservesPixels(t *testing.T) {
	src := image.NewNRGBA(image.Rect(0, 0, 2, 1))
	src.SetNRGBA(0, 0, color.NRGBA{R: 255, A: 255})
	src.SetNRGBA(1, 0, color.NRGBA{R: 255, A: 0})

	var data bytes.Buffer
	if err := webp.Encode(&data, src, webp.Options{Lossless: true, Exact: true}); err != nil {
		t.Fatalf("failed to encode WebP: %v", err)
	}

	img, err := imageutil.Decode(bytes.NewReader(data.Bytes()))
	if err != nil {
		t.Fatalf("failed to decode WebP: %v", err)
	}

	for x, want := range []color.NRGBA{{R: 255, A: 255}, {R: 255, A: 0}} {
		got := color.NRGBAModel.Convert(img.At(x, 0)).(color.NRGBA)
		if got != want {
			t.Errorf("pixel at %d,0: got %#v, want %#v", x, got, want)
		}
	}
}

func TestDecodePNG(t *testing.T) {
	src := image.NewNRGBA(image.Rect(0, 0, 1, 1))
	src.SetNRGBA(0, 0, color.NRGBA{G: 255, A: 255})

	var data bytes.Buffer
	if err := png.Encode(&data, src); err != nil {
		t.Fatalf("failed to encode PNG: %v", err)
	}

	img, err := imageutil.Decode(bytes.NewReader(data.Bytes()))
	if err != nil {
		t.Fatalf("failed to decode PNG: %v", err)
	}

	got := color.NRGBAModel.Convert(img.At(0, 0)).(color.NRGBA)
	want := color.NRGBA{G: 255, A: 255}
	if got != want {
		t.Errorf("pixel: got %#v, want %#v", got, want)
	}
}
