package pack

// PackOptions controls image preparation and atlas packing.
type PackOptions struct {
	MaxSize   int
	Padding   int
	Trim      bool
	Dedupe    bool
	Heuristic string
}

func DefaultPackOptions() PackOptions {
	return PackOptions{
		MaxSize:   2048,
		Padding:   1,
		Trim:      true,
		Dedupe:    true,
		Heuristic: BestHeuristic,
	}
}
