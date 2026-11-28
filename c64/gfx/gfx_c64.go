//go:build c64

package gfx

// The functions of the assembly (gfx.rat, gfx_hires.rat, gfx_mc.rat).

// Text returns to the text screen at $0400.
func Text()

// Clear clears the bitmap or the character set (with DoubleBuffer: the
// hidden one).
func Clear()

// Plot sets a pixel with Pen; pixels outside the screen are ignored. x is
// 0-319 (hires) or 0-159 (multicolour); 0-127 and 0-63 in a character
// set.
func Plot(x, y int16)

// Point reports whether a pixel is set (in the multicolour modes: whether
// it is not of pen 0); false outside the screen.
func Point(x uint16, y byte) bool

// Line draws a line with Pen (Bresenham), both ends included; the parts
// outside the screen are left out. Horizontal and vertical lines are the
// fastest.
func Line(x0, y0, x1, y1 int16)

// HLine draws the horizontal line from x0 to x1 (in any order) at y:
// whole bytes at a time.
func HLine(x0, x1, y int16)

// VLine draws the vertical line from y0 to y1 (in any order) at x, going
// down one column.
func VLine(x, y0, y1 int16)

// FillRect fills a rectangle (nothing if w or h is not positive).
func FillRect(x, y, w, h int16)

// Rect draws the outline of a rectangle (nothing if w or h is not
// positive).
func Rect(x, y, w, h int16)

// Flip shows what was drawn since DoubleBuffer or the last Flip; the
// bitmap that was on the screen is the one that is drawn into now. It is
// one store to a register; call it after hw.WaitFrame for a change
// between two frames. Only after DoubleBuffer.
func Flip()

// SingleBuffer ends double buffering: the first bitmap is on the screen
// and is drawn into. Only in a program that calls DoubleBuffer.
func SingleBuffer()

func setMode(m byte)
func show()
func colors(v byte)
func fill1000(page, v byte)
func cell(col, row, v byte)
func chars(color, rest byte)
func koala(p *byte)
func double()
func circle(cx, cy, r int16)
