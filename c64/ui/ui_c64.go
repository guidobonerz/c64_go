//go:build c64

package ui

// The four functions are entry points of one routine in ui.rat.

// Frame draws the lines of a box; what is inside stays.
func Frame(col, row, w, h byte, border Border, color byte)

// Panel draws a box and clears its inside.
func Panel(col, row, w, h byte, border Border, color byte)

// TitledFrame is Frame with a title in the top line, from the third
// column. A title longer than w-4 is cut off. Put spaces around the text
// for a gap in the line: " OPTIONS ".
func TitledFrame(col, row, w, h byte, border Border, color byte, title string)

// TitledPanel is Panel with a title in the top line (see TitledFrame).
func TitledPanel(col, row, w, h byte, border Border, color byte, title string)
