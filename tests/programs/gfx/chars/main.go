// Test of the character sets of c64/gfx (HiresChars, MulticolorChars):
// pixels, clipping at the edges of the 128 x 128 square, lines across the
// cell rows (128 bytes apart), double buffering, and the bitmap again
// afterwards. (The lines of c64/g3d in the character sets: the test g3d.)
// Border green when all checks pass; the numbers of the failing checks are
// printed.
package main

import (
	"github.com/guidobonerz/c64_go/c64/gfx"
	"github.com/guidobonerz/c64_go/c64/hw"
)

//c64:at $6000
var bmp [8000]byte

//c64:at $4000
var mtx [1000]byte

//c64:at $4800
var cs [2048]byte

//c64:at $5000
var cs2 [2048]byte

var fails [16]byte
var nfails byte

func check(n byte, ok bool) {
	if !ok && nfails < 16 {
		fails[nfails] = n
		nfails++
	}
}

// The bits that are set in the bytes of b (most of them are 0).
func bits(b []byte) uint16 {
	c := uint16(0)
	for _, v := range b {
		for v != 0 {
			v &= v - 1
			c++
		}
	}
	return c
}

// A sum of the bytes of b (to see that they stay the same).
func sum(b []byte) uint16 {
	s, x := uint16(0), byte(0)
	for i, v := range b {
		s += uint16(v)
		x ^= v + byte(i)
	}
	return s ^ uint16(x)<<8
}

// The bits that are set in the character set.
func nbits() uint16 { return bits(cs[:]) }

func hiresChars() {
	gfx.HiresChars(hw.White, hw.Black)
	// what must not change: the second character set
	second := sum(cs2[:])
	// 30: the screen: the square of the 256 characters, the colours
	check(30, mtx[4*40+12] == 0 && mtx[4*40+27] == 15 && mtx[19*40+12] == 240 && mtx[19*40+27] == 255 &&
		mtx[0] == 0 && mtx[4*40+11] == 0 && mtx[999] == 0 &&
		hw.ColorRAM[4*40+12]&15 == hw.White && hw.ColorRAM[19*40+27]&15 == hw.White && hw.ColorRAM[0]&15 == hw.Black &&
		hw.VIC.Memory&0xfe == 0x02 && hw.VIC.Control1&0x60 == 0 && hw.CIA2.PRA&3 == 2)
	screen := sum(mtx[:])
	// 31-32: the corners of the square, in characters 0 and 255
	gfx.Plot(0, 0)
	gfx.Plot(127, 127)
	check(31, cs[0] == 0x80 && cs[2047] == 0x01 && nbits() == 2)
	check(32, gfx.Point(0, 0) && gfx.Point(127, 127) && !gfx.Point(1, 0) && !gfx.Point(128, 0) && !gfx.Point(0, 128))
	// 33: nothing outside the square
	gfx.Plot(128, 0)
	gfx.Plot(0, 128)
	gfx.Plot(-1, 5)
	gfx.Plot(5, -1)
	check(33, nbits() == 2)
	// 34: lines through all cell rows, cut to the square
	gfx.Clear()
	gfx.Line(0, 0, 127, 127)
	diagonal := nbits() == 128 && gfx.Point(64, 64) && gfx.Point(127, 127)
	gfx.Clear()
	gfx.Line(-20, 10, 200, 10)
	gfx.VLine(3, -5, 300)
	check(34, diagonal && nbits() == 128+127 && gfx.Point(127, 10) && gfx.Point(3, 127))
	// 35: a slanted line and a circle that leave the square, a rectangle at
	// its edge (8 x 8 of it inside), fast lines
	gfx.Clear()
	gfx.Line(-10, -10, 140, 50)
	gfx.Circle(64, 64, 70)
	some := nbits() > 100
	gfx.Clear()
	gfx.FillRect(120, 120, 20, 20)
	rect := nbits() == 64
	gfx.Clear()
	gfx.FLine(0, 100, 127, 103)
	check(35, some && rect && nbits() == 128 && gfx.Point(0, 100) && gfx.Point(127, 103))
	// 36: the other memory is as it was
	check(36, sum(cs2[:]) == second && sum(mtx[:]) == screen)
	// 37-38: double buffering: the second set is drawn into, then the first
	gfx.DoubleBuffer()
	check(37, bits(cs2[:]) == 0 && hw.VIC.Memory&0xfe == 0x02)
	first := sum(cs[:])
	gfx.Plot(1, 0)
	gfx.Flip()
	shown := hw.VIC.Memory & 0xfe // (bit 0 reads as 1)
	gfx.Plot(2, 0)
	check(38, cs2[0] == 0x40 && shown == 0x04 && cs[0]&0x20 != 0 && sum(cs[:]) != first)
	gfx.Clear()
	check(38, nbits() == 0 && cs2[0] == 0x40)
	gfx.SingleBuffer()
	check(39, hw.VIC.Memory&0xfe == 0x02)
}

func multicolorChars() {
	// 40: multicolour: pens 1-3, the corners, nothing outside
	gfx.MulticolorChars(hw.Black, hw.Red, hw.Green, hw.Blue)
	check(40, hw.ColorRAM[4*40+12]&15 == 8|hw.Blue && hw.ColorRAM[0]&15 == 0 && hw.VIC.Control2&0x10 != 0 &&
		hw.VIC.Background[1]&15 == hw.Red && hw.VIC.Background[2]&15 == hw.Green)
	gfx.Pen = 3
	gfx.Plot(0, 0)
	gfx.Plot(63, 127)
	gfx.Plot(64, 0)
	gfx.Plot(0, 128)
	gfx.Pen = 2
	gfx.Plot(1, 0)
	check(41, cs[0] == 0xe0 && cs[2047] == 0x03 && nbits() == 5 && gfx.Point(63, 127) && !gfx.Point(64, 127) && !gfx.Point(2, 0))
	// 42: lines cut to the 64 pixels, cell rows 128 bytes apart
	gfx.Clear()
	gfx.Pen = 1
	gfx.Line(0, 8, 100, 8)
	gfx.Line(10, 0, 20, 31)
	check(42, cs[128] == 0x55 && cs[128+15*8] == 0x55 && bits(cs[:128]) == 8 && nbits() == 64+32-1)
}

func bitmapAgain() {
	// 45: the hires bitmap again: all of its 320 x 200, and the character
	// set is not drawn into
	chars := sum(cs[:])
	gfx.Hires(hw.White, hw.Black)
	gfx.Pen = 1
	gfx.Plot(319, 199)
	gfx.Line(0, 150, 319, 150)
	gfx.Line(0, 160, 250, 190)
	check(45, gfx.Point(319, 199) && gfx.Point(200, 150) && gfx.Point(250, 190) && gfx.Point(0, 160) && sum(cs[:]) == chars)
	gfx.Text()
}

func main() {
	hiresChars()
	multicolorChars()
	bitmapAgain()
	for i := byte(0); i < nfails; i++ {
		print("FAIL ", fails[i], "\n")
	}
	if nfails == 0 {
		hw.VIC.Border = hw.Green
	} else {
		hw.VIC.Border = hw.Red
	}
}
