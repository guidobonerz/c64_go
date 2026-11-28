// Package ui draws text-mode user interface elements: boxes made of the
// PETSCII line characters, with square or round corners, optionally with
// a title in the top line and a cleared inside.
//
//	ui.Frame(2, 2, 20, 8, ui.Round, hw.White)
//	ui.TitledPanel(10, 6, 24, 10, ui.Square, hw.Yellow, " OPTIONS ")
//
// Positions are in characters: column 0-39, row 0-24. A box is w columns
// wide and h rows high, lines included, so the inside is w-2 by h-2. A
// box that is smaller than 2 x 2 or does not fit on the screen is not
// drawn.
//
// A frame draws only the lines and leaves what is inside; a panel also
// clears the inside (spaces in the colour of the box), for a window on
// top of other text.
//
// The boxes are written straight into the screen and colour memory (the
// screen that package text uses, see text.SetScreenAddr); the cursor does
// not move. Round corners need the upper case / graphics character set
// (the default): after text.Lowercase they show as letters. Square
// corners and the lines are in both sets.
package ui

import "github.com/guidobonerz/c64_go/c64/text"

// Border selects the corners of a box.
type Border byte

// The corners of a box.
const (
	Square Border = 0
	Round  Border = 1
)

// screen points at the address of the screen in use; ui.rat reads it.
var screen = &text.ScreenAddr
