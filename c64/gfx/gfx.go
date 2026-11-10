// Package gfx draws on the bitmap screen: hires (320x200, two colours per
// 8x8 cell) and multicolour (160x200, four colours per cell).
//
// The bitmap uses VIC bank 1: colour matrix at $4000, bitmap at $6000
// (the load address of Koala pictures). The program and its variables must
// stay below $4000; the compiler checks that.
//
//	gfx.Hires(hw.White, hw.Black)
//	gfx.Line(0, 0, 319, 199)
//	gfx.Circle(160, 100, 50)
package gfx

import (
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/mem"
)

// Addresses of the bitmap and its colour matrix.
const (
	BitmapAddr = 0x6000
	MatrixAddr = 0x4000
	colorRAM   = 0xd800
)

//c64:at $6000
var bitmap [8000]byte

//c64:at $4000
var matrix [1000]byte

// Pen is the colour that Plot, Line, Rect and Circle draw with: 1 sets
// and 0 clears pixels in hires mode; 0-3 select the colour in multicolour
// mode.
var Pen byte = 1

var multicolor bool

var rowAddr = [25]uint16{
	0, 320, 640, 960, 1280, 1600, 1920, 2240, 2560, 2880,
	3200, 3520, 3840, 4160, 4480, 4800, 5120, 5440, 5760, 6080,
	6400, 6720, 7040, 7360, 7680,
}

var hiresMask = [8]byte{0x80, 0x40, 0x20, 0x10, 0x08, 0x04, 0x02, 0x01}
var mcMask = [4]byte{0xc0, 0x30, 0x0c, 0x03}
var mcShift = [4]byte{6, 4, 2, 0}

func bitmapMode() {
	hw.SetVICBank(1)
	hw.VIC.Memory = 0x08 // matrix at +$0000, bitmap at +$2000
	hw.VIC.Control1 = hw.VIC.Control1&0xbf | 0x20
}

// Hires switches to the hires bitmap with foreground and background
// colours and clears it.
func Hires(fg, bg byte) {
	multicolor = false
	Clear()
	SetColors(fg, bg)
	bitmapMode()
	hw.VIC.Control2 &^= 0x10
}

// Multicolor switches to the multicolour bitmap: pen 0 is the background
// colour bg, pens 1-3 are c1, c2, c3.
func Multicolor(bg, c1, c2, c3 byte) {
	multicolor = true
	Clear()
	mem.Fill(MatrixAddr, 1000, c1<<4|c2&15)
	mem.Fill(colorRAM, 1000, c3)
	hw.VIC.Background[0] = bg
	bitmapMode()
	hw.VIC.Control2 |= 0x10
}

// Text returns to the text screen at $0400.
func Text() {
	hw.VIC.Control1 &^= 0x20
	hw.VIC.Control2 &^= 0x10
	hw.SetVICBank(0)
	hw.VIC.Memory = 0x15
}

// Clear clears the bitmap.
func Clear() { mem.Fill(BitmapAddr, 8000, 0) }

// SetColors sets the hires colours of all cells.
func SetColors(fg, bg byte) { mem.Fill(MatrixAddr, 1000, fg<<4|bg&15) }

// SetCellColors sets the hires colours of one 8x8 cell (col 0-39, row 0-24).
func SetCellColors(col, row, fg, bg byte) {
	matrix[rowAddr[row]/8+uint16(col)] = fg<<4 | bg&15
}

// Plot sets a pixel with Pen. x is 0-319 (hires) or 0-159 (multicolour).
func Plot(x int16, y int16) {
	if x < 0 || y < 0 || y >= 200 {
		return
	}
	if multicolor {
		if x >= 160 {
			return
		}
		plotMC(byte(x), byte(y), Pen)
		return
	}
	if x >= 320 {
		return
	}
	plotHires(uint16(x), byte(y))
}

func plotHires(x uint16, y byte) {
	off := rowAddr[y>>3] + x&^7 + uint16(y&7)
	if Pen != 0 {
		bitmap[off] |= hiresMask[x&7]
	} else {
		bitmap[off] &^= hiresMask[x&7]
	}
}

func plotMC(x, y, c byte) {
	off := rowAddr[y>>3] + uint16(x>>2)*8 + uint16(y&7)
	k := x & 3
	bitmap[off] = bitmap[off]&^mcMask[k] | (c&3)<<mcShift[k]
}

// Point reports whether a hires pixel is set.
func Point(x uint16, y byte) bool {
	off := rowAddr[y>>3] + x&^7 + uint16(y&7)
	return bitmap[off]&hiresMask[x&7] != 0
}

func abs(v int16) int16 {
	if v < 0 {
		return -v
	}
	return v
}

// Line draws a line with Pen (Bresenham).
func Line(x0, y0, x1, y1 int16) {
	dx := abs(x1 - x0)
	dy := -abs(y1 - y0)
	sx, sy := int16(1), int16(1)
	if x0 > x1 {
		sx = -1
	}
	if y0 > y1 {
		sy = -1
	}
	err := dx + dy
	for {
		Plot(x0, y0)
		if x0 == x1 && y0 == y1 {
			return
		}
		e2 := err + err
		if e2 >= dy {
			err += dy
			x0 += sx
		}
		if e2 <= dx {
			err += dx
			y0 += sy
		}
	}
}

// Rect draws the outline of a rectangle.
func Rect(x, y, w, h int16) {
	Line(x, y, x+w-1, y)
	Line(x, y+h-1, x+w-1, y+h-1)
	Line(x, y, x, y+h-1)
	Line(x+w-1, y, x+w-1, y+h-1)
}

// FillRect fills a rectangle.
func FillRect(x, y, w, h int16) {
	for j := y; j < y+h; j++ {
		Line(x, j, x+w-1, j)
	}
}

// Circle draws a circle (midpoint algorithm).
func Circle(cx, cy, r int16) {
	x, y := r, int16(0)
	err := 1 - r
	for x >= y {
		Plot(cx+x, cy+y)
		Plot(cx+y, cy+x)
		Plot(cx-y, cy+x)
		Plot(cx-x, cy+y)
		Plot(cx-x, cy-y)
		Plot(cx-y, cy-x)
		Plot(cx+y, cy-x)
		Plot(cx+x, cy-y)
		y++
		if err < 0 {
			err += 2*y + 1
		} else {
			x--
			err += 2*(y-x) + 1
		}
	}
}

// ShowKoala shows a Koala Painter picture (the .kla file with its 2-byte
// load address, 10003 bytes) in multicolour mode.
func ShowKoala(pic []byte) {
	if len(pic) < 10003 {
		return
	}
	multicolor = true
	copy(mem.Bytes(BitmapAddr, 8000), pic[2:8002])
	copy(mem.Bytes(MatrixAddr, 1000), pic[8002:9002])
	copy(mem.Bytes(colorRAM, 1000), pic[9002:10002])
	hw.VIC.Background[0] = pic[10002]
	bitmapMode()
	hw.VIC.Control2 |= 0x10
}
