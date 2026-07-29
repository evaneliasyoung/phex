package imageutil

import (
	"fmt"
	"image"
	_ "image/gif"
	_ "image/jpeg"
	_ "image/png"
	"io"

	"github.com/h2non/filetype"
	"github.com/h2non/filetype/matchers"
	_ "golang.org/x/image/bmp"
	_ "golang.org/x/image/tiff"
	webp "golang.org/x/image/webp"
)

// Decode decodes an image, using the x/image WebP decoder explicitly so image
// format registration from the WebP encoder cannot select a lossy YCbCr path.
func Decode(r io.ReadSeeker) (image.Image, error) {
	kind, err := filetype.MatchReader(r)
	if err != nil {
		return nil, fmt.Errorf("failed to detect image format: %w", err)
	}

	if _, err := r.Seek(0, io.SeekStart); err != nil {
		return nil, fmt.Errorf("failed to rewind image: %w", err)
	}

	if kind == matchers.TypeWebp {
		return webp.Decode(r)
	}

	img, _, err := image.Decode(r)
	return img, err
}
