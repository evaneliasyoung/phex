package cmd

import (
	"errors"

	"github.com/evaneliasyoung/phex/internal/cli"
	"github.com/evaneliasyoung/phex/internal/pack"
	"github.com/spf13/cobra"
)

var packOutputDir string
var packName string
var packOptions = pack.DefaultPackOptions()
var noTrim bool
var noDedupe bool

var packCmd = &cobra.Command{
	Use:   "pack <input-dir>",
	Short: "Build a Phaser 3 sprite atlas from images",
	Long: `Pack a directory of images into a single sprite sheet (atlas) and JSON for Phaser 3.

Input should be a folder containing images (optionally in subfolders). The output includes a
sprite sheet image (e.g., WebP/PNG) and a Phaser 3 JSON describing frames. Phex can trim
transparent borders, deduplicate identical frames, and use an optimal bin-packing layout.`,
	Args: func(cmd *cobra.Command, args []string) error {
		if len(args) < 1 {
			return errors.New("pack requires a source directory")
		}
		return nil
	},
	Run: func(cmd *cobra.Command, args []string) {
		packOptions.Trim = !noTrim
		packOptions.Dedupe = !noDedupe
		err := cli.RunPack(args[0], packOutputDir, packName, packOptions)
		cobra.CheckErr(err)
	},
}

func init() {
	rootCmd.AddCommand(packCmd)

	packCmd.Flags().StringVarP(&packName, "name", "n", "atlas", "The name of the sprite sheets and the atlas file")
	packCmd.Flags().StringVarP(&packOutputDir, "output", "o", "./output", "Output directory for atlas and images")
	packCmd.Flags().IntVarP(&packOptions.MaxSize, "maxsize", "m", packOptions.MaxSize, "Maximum width/height of output sheets")
	packCmd.Flags().IntVarP(&packOptions.Padding, "padding", "p", packOptions.Padding, "Padding pixels between sprites in the sheet")
	packCmd.Flags().BoolVar(&noTrim, "no-trim", false, "Keep transparent borders around sprites")
	packCmd.Flags().IntVar(&packOptions.TrimThreshold, "trim-threshold", packOptions.TrimThreshold, "Alpha threshold for trimming (1-255); lower values are transparent")
	packCmd.Flags().BoolVar(&noDedupe, "no-dedupe", false, "Keep identical sprites as separate frames")
	packCmd.Flags().StringVar(&packOptions.Heuristic, "heuristic", packOptions.Heuristic, "Packing heuristic: best, short-side-fit, long-side-fit, area-fit, bottom-left, or contact-point")
}
