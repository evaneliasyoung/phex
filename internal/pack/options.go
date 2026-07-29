package pack

import "fmt"

// PackOptions controls image preparation and atlas packing.
type PackOptions struct {
	MaxSize       int
	Padding       int
	Trim          bool
	TrimThreshold int
	Dedupe        bool
	Heuristic     string
}

func DefaultPackOptions() PackOptions {
	return PackOptions{
		MaxSize:       2048,
		Padding:       1,
		Trim:          true,
		TrimThreshold: 1,
		Dedupe:        true,
		Heuristic:     BestHeuristic,
	}
}

func (o PackOptions) Validate() error {
	if o.TrimThreshold < 1 || o.TrimThreshold > 255 {
		return fmt.Errorf("trim threshold must be between 1 and 255, got %d", o.TrimThreshold)
	}
	return nil
}
