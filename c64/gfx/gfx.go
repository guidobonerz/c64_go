// Package gfx draws on the bitmap screen: hires (320x200, two colours per
// 8x8 cell) and multicolour (160x200, four colours per cell); and the same
// drawing in a character set of 16 x 16 characters (see below).
//
// The bitmap uses VIC bank 1: colour matrix at $4000, bitmap at $6000
// (the load address of Koala pictures). The program and its variables must
// stay below $4000; the compiler checks that.
//
//	gfx.Hires(hw.White, hw.Black)
//	gfx.Line(0, 0, 319, 199)
//	gfx.Circle(160, 100, 50)
//	gfx.Text()
//
// The drawing is assembly (gfx_hires.rat, gfx_mc.rat), one set of routines
// for hires and one for multicolour. A program only contains the routines
// of the modes it switches to (Hires, Multicolor, HiresChars,
// MulticolorChars, ShowKoala), and the code for FLine and for double
// buffering only if it calls FLine and DoubleBuffer. Call one of the mode
// functions before drawing: the drawing functions belong to the mode that
// was switched to last.
//
// # Double buffering
//
// DoubleBuffer gives a second bitmap (at $A000, VIC bank 2): everything is
// drawn into the bitmap that is not on the screen, and Flip shows it.
//
//	gfx.Hires(hw.White, hw.Black)
//	gfx.DoubleBuffer()
//	for {
//		gfx.Clear()
//		gfx.Line(0, 0, x, 199)
//		hw.WaitFrame()
//		gfx.Flip()
//	}
//
// # Character sets
//
// HiresChars and MulticolorChars draw into a character set instead: 256
// characters in a square of 16 x 16 in the middle of the text screen
// (CharsCol, CharsRow), 128 x 128 pixels of hires or 64 x 128 of
// multicolour. Everything else is the same: the drawing functions,
// DoubleBuffer (a second character set) and c64/g3d. The picture is
// smaller, and so is everything that is done with it: clearing it is 2048
// bytes instead of 8000.
//
// The screen matrix is at $4000 (VIC bank 1), the character set at $4800,
// the second one at $5000. The other cells of the screen show characters
// of the square too, in the background colour: in multicolour that hides
// them only for a background colour of 0-7.
//
// # Clipping
//
// The drawing functions leave out what is outside the screen: a line may
// start at (-50, 100). A program that never draws outside can switch the
// checks off for the whole program: see the package c64/gfx/unclipped.
//
// # Interrupts
//
// The routines use the registers of the runtime and a few zero-page bytes
// of their own, which the dispatcher of c64/irq does not save: do not draw
// in an interrupt handler while the main program draws.
package gfx

import (
	"github.com/guidobonerz/c64_go/c64/gfx/internal/gfxcircle"
	"github.com/guidobonerz/c64_go/c64/gfx/internal/gfxdbuf"
	"github.com/guidobonerz/c64_go/c64/gfx/internal/gfxfline"
	"github.com/guidobonerz/c64_go/c64/gfx/internal/gfxhb"
	"github.com/guidobonerz/c64_go/c64/gfx/internal/gfxhc"
	"github.com/guidobonerz/c64_go/c64/gfx/internal/gfxmb"
	"github.com/guidobonerz/c64_go/c64/gfx/internal/gfxmc"
	"github.com/guidobonerz/c64_go/c64/gfx/unclipped"
	"github.com/guidobonerz/c64_go/c64/hw"
)

// (c64/gfx/unclipped is imported so that its assembly comes before the
// routines here, which ask for its definition.)
const _ = unclipped.Feature

const (
	// BitmapAddr is the address of the bitmap.
	BitmapAddr = 0x6000
	// MatrixAddr is the address of its colour matrix (and of the screen
	// of the modes with characters).
	MatrixAddr = 0x4000
	// Bitmap2Addr is the address of the second bitmap of DoubleBuffer
	// (RAM under the BASIC ROM, which is switched off while there are
	// two bitmaps).
	Bitmap2Addr = 0xa000
	// Matrix2Addr is the address of its colour matrix.
	Matrix2Addr = 0x8000
	// CharsetAddr is the address of the character set that HiresChars
	// and MulticolorChars draw into.
	CharsetAddr = 0x4800
	// Charset2Addr is the address of the second one of DoubleBuffer.
	Charset2Addr = 0x5000
	// CharsCol is the column of the text screen where the square of
	// HiresChars and MulticolorChars starts (it has columns 12-27).
	CharsCol = 12
	// CharsRow is its first row (rows 4-19).
	CharsRow = 4
)

// The memory the modes use: placed (not loaded), so that the compiler
// checks that the program ends below it.

//c64:at $6000
var bitmap [8000]byte

//c64:at $4000
var matrix [1000]byte

//c64:at $4800
var charset [4096]byte

// Pen is what Plot and the shapes draw with: 1 sets and 0 clears pixels
// in the hires modes; 0-3 select the background or one of the three
// colours in the multicolour modes.
var Pen byte = 1

// The mode that is drawn in.
const (
	modeMC    = 0x80 // two bits per pixel
	modeChars = 0x40 // into the character set
)

var mode byte

// Not 0: the next Line is a fast one (FLine).
var fast byte

// Work registers of the assembly, next to those of the runtime.
//
//c64:zp
var wt [8]byte

// Hires switches to the hires bitmap (320 x 200) with foreground and
// background colours and clears it.
func Hires(fg, bg byte) {
	gfxhb.Use()
	setMode(0)
	Clear()
	colors(fg<<4 | bg&15)
	show()
}

// Multicolor switches to the multicolour bitmap (160 x 200) and clears
// it: pen 0 is the background colour bg, pens 1-3 are c1, c2, c3.
func Multicolor(bg, c1, c2, c3 byte) {
	gfxmb.Use()
	setMode(modeMC)
	Clear()
	colors(c1<<4 | c2&15)
	fill1000(0xd8, c3)
	hw.VIC.Background[0] = bg
	show()
}

// HiresChars switches to a hires character set of 16 x 16 characters
// (128 x 128 pixels) in the middle of the screen, in the colours fg and
// bg, and clears it. It is drawn into like the hires bitmap.
func HiresChars(fg, bg byte) {
	gfxhc.Use()
	setMode(modeChars)
	Clear()
	chars(fg, bg)
	hw.VIC.Background[0] = bg
	show()
}

// MulticolorChars switches to a multicolour character set of 16 x 16
// characters (64 x 128 pixels) in the middle of the screen and clears it:
// pen 0 is the background bg, pens 1-3 are c1, c2 and c3 (c3 0-7; the
// background should be 0-7 too, see the package). It is drawn into like
// the multicolour bitmap.
func MulticolorChars(bg, c1, c2, c3 byte) {
	gfxmc.Use()
	setMode(modeMC | modeChars)
	Clear()
	chars(8|c3&7, bg&7)
	hw.VIC.Background[0] = bg
	hw.VIC.Background[1] = c1
	hw.VIC.Background[2] = c2
	show()
}

// ShowKoala shows a Koala Painter picture (the .kla file with its 2-byte
// load address, 10003 bytes) in multicolour mode; false if it is too
// short.
func ShowKoala(pic []byte) bool {
	if len(pic) < 10003 {
		return false
	}
	gfxmb.Use()
	setMode(modeMC)
	koala(&pic[0])
	show()
	return true
}

// Width returns the width of the screen that is drawn into, in pixels of
// the mode: 320 (hires), 160 (multicolour), 128 or 64 (character sets).
func Width() int16 {
	switch mode {
	case 0:
		return 320
	case modeMC:
		return 160
	case modeChars:
		return 128
	}
	return 64
}

// Height returns its height: 200, or 128 for a character set.
func Height() int16 {
	if mode&modeChars != 0 {
		return 128
	}
	return 200
}

// SetColors sets the colours of all cells of the hires bitmap (of the one
// that is drawn into).
func SetColors(fg, bg byte) { colors(fg<<4 | bg&15) }

// SetCellColors sets the hires colours of one 8x8 cell (col 0-39, row
// 0-24) of the bitmap that is drawn into.
func SetCellColors(col, row, fg, bg byte) { cell(col, row, fg<<4|bg&15) }

// FLine draws the same line as Line, the fast way: a flat line (at least
// 8 pixels across for each line down, both ends on the screen) is stored
// in horizontal runs, whole bytes at a time, about three times as fast.
// The price is some 300 bytes of code in the program.
func FLine(x0, y0, x1, y1 int16) {
	gfxfline.Use()
	fast = 0x80
	Line(x0, y0, x1, y1)
}

// Circle draws a circle (midpoint algorithm).
func Circle(cx, cy, r int16) {
	gfxcircle.Use()
	circle(cx, cy, r)
}

// DoubleBuffer starts double buffering: there are two bitmaps now, the
// one on the screen and a hidden one, and everything is drawn into the
// hidden one until Flip shows it. A picture that moves is then never seen
// half drawn. Clear, SetColors and SetCellColors work on the hidden one
// too. Call it after the mode function, once; SingleBuffer, Text or the
// next mode function end it.
//
// The second bitmap is at $A000 with its colour matrix at $8000 (VIC bank
// 2); it starts cleared, with the colours of the first. $A000 is under
// the BASIC ROM, which is switched off until the double buffering ends
// (the program does not need it; the KERNAL stays). Sprites need their
// pointers in both matrices ($43F8, $83F8).
//
// For a character set the second one is at $5000, with the same screen;
// nothing is switched off.
//
// The two bitmaps take turns, so the hidden one holds the picture before
// the last: clear it for every picture (Clear, five frames for a bitmap),
// or keep what was drawn into each of the two and take that away again
// (examples/cube3d).
func DoubleBuffer() {
	gfxdbuf.Use()
	double()
}
