// Test of c64/gfx with the package c64/gfx/unclipped (no checks against
// the screen): the test gfx with everything on the screen. Draws in hires
// and multicolour mode, checks the bitmap, returns to the text screen.
// Border green when all checks pass; the numbers of the failing checks
// are printed.
package main

import (
	"github.com/guidobonerz/c64_go/c64/gfx"
	"github.com/guidobonerz/c64_go/c64/gfx/unclipped"
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/mem"
)

//c64:at $6000
var bmp [8000]byte

//c64:at $a000
var bmp2 [8000]byte

//c64:at $4000
var mtx [1000]byte

//c64:at $8000
var mtx2 [1000]byte

var fails [16]byte
var nfails byte

func check(n byte, ok bool) {
	if !ok && nfails < 16 {
		fails[nfails] = n
		nfails++
	}
}

// The bits that are set in the bitmap (most of its bytes are 0).
func bits() uint16 {
	c := uint16(0)
	for _, v := range bmp {
		for v != 0 {
			v &= v - 1
			c++
		}
	}
	return c
}

func hires() {
	gfx.Hires(hw.White, hw.Black)
	// 1-3: plot, line, point
	gfx.Plot(10, 5)
	check(1, gfx.Point(10, 5) && !gfx.Point(11, 5) && bmp[5+8] == 0x20)
	gfx.Line(0, 199, 319, 0)
	check(2, gfx.Point(0, 199) && gfx.Point(319, 0) && (gfx.Point(160, 100) || gfx.Point(159, 100)))
	gfx.Pen = 0
	gfx.Plot(10, 5)
	check(3, !gfx.Point(10, 5))
	// 4: circle and rectangle
	gfx.Pen = 1
	gfx.Circle(100, 100, 20)
	gfx.Rect(200, 20, 50, 30)
	check(4, gfx.Point(120, 100) && gfx.Point(100, 80) && gfx.Point(249, 49) && !gfx.Point(100, 100) &&
		gfx.Point(200, 20) && gfx.Point(249, 20) && gfx.Point(200, 49) && !gfx.Point(250, 49) && !gfx.Point(249, 50))
	// 5: cell colours, all colours
	gfx.SetCellColors(3, 2, hw.Red, hw.Blue)
	check(5, mtx[83] == 0x26 && mtx[82] == 0x10 && mtx[84] == 0x10)
	gfx.SetCellColors(39, 24, hw.Green, hw.Yellow)
	gfx.SetCellColors(0, 0, hw.Cyan, hw.Purple)
	check(5, mtx[999] == 0x57 && mtx[0] == 0x34 && mtx[998] == 0x10)
	gfx.SetColors(hw.Black, hw.White)
	check(5, mtx[0] == 0x01 && mtx[999] == 0x01)
	// 6-7: filled rectangles: whole bytes and the masks at both ends
	gfx.Clear()
	gfx.FillRect(3, 8, 10, 2)
	check(6, bmp[320] == 0x1f && bmp[328] == 0xf8 && bmp[329] == 0xf8 && bmp[322] == 0 && bmp[336] == 0)
	gfx.Pen = 0
	gfx.FillRect(5, 8, 2, 1)
	gfx.Pen = 1
	gfx.FillRect(300, 190, 20, 10)
	gfx.FillRect(0, 16, 40, 1)
	gfx.FillRect(50, 50, 0, 5)
	gfx.FillRect(50, 50, 5, -1)
	check(7, bmp[320] == 0x19 && bmp[7999] == 0xff && bmp[7680+296] == 0x0f && bmp[640+32] == 0xff && bmp[640+40] == 0 &&
		!gfx.Point(50, 50) && !gfx.Point(49, 50))
	// 8-10: lines in all directions, to the left and up, across cell edges
	gfx.Clear()
	gfx.Line(100, 50, 60, 40)
	gfx.Line(10, 90, 14, 60)
	gfx.Line(200, 100, 263, 100)
	check(8, gfx.Point(100, 50) && gfx.Point(60, 40) && gfx.Point(80, 45) && !gfx.Point(80, 44))
	check(9, gfx.Point(10, 90) && gfx.Point(14, 60) && gfx.Point(12, 75) && !gfx.Point(13, 75))
	check(10, gfx.Point(200, 100) && gfx.Point(263, 100) && !gfx.Point(199, 100) && !gfx.Point(264, 100))
	// 11: the diagonals step in x and y every time
	gfx.Line(7, 7, 9, 9)
	gfx.Line(40, 23, 38, 25)
	check(11, bmp[7] == 0x01 && bmp[320+8] == 0x80 && bmp[320+9] == 0x40 &&
		gfx.Point(40, 23) && gfx.Point(39, 24) && gfx.Point(38, 25))
	// 12-13: flat lines, pixel by pixel (Line) and in runs (FLine): 8, 16
	// and 8 pixels on three lines, the same from the right; HLine, VLine
	gfx.Clear()
	gfx.Line(0, 50, 31, 52)
	gfx.FLine(31, 60, 0, 58)
	gfx.FLine(40, 50, 71, 52)
	gfx.Line(71, 60, 40, 58)
	gfx.HLine(90, 85, 50)
	gfx.HLine(0, 3, 51)
	gfx.VLine(100, 54, 49)
	gfx.VLine(101, 190, 199)
	check(12, bmp[1920+40+2] == 0xff && bmp[1920+48+2] == 0 && bmp[1920+48+3] == 0xff &&
		bmp[1920+56+3] == 0xff && bmp[1920+64+3] == 0 && bmp[1920+64+4] == 0xff &&
		bmp[2240+40+2] == 0xff && bmp[2240+48+3] == 0xff && bmp[2240+56+3] == 0xff && bmp[2240+64+4] == 0xff)
	check(12, bmp[1920+80+2] == 0x07 && bmp[1920+88+2] == 0xe0 && bmp[1920+3] == 0xf0 &&
		bmp[1920+96] == 0 && bmp[1920+96+1] == 0x08 && bmp[1920+96+6] == 0x08 && bmp[1920+96+7] == 0 &&
		bmp[7360+96+5] == 0 && bmp[7360+96+6] == 0x04 && bmp[7680+96+7] == 0x04)
	check(13, bmp[1920+2] == 0xff && bmp[1920+8+2] == 0 && bmp[1920+8+3] == 0xff && bmp[1920+16+3] == 0xff &&
		bmp[1920+24+3] == 0 && bmp[1920+24+4] == 0xff && bmp[2240+2] == 0xff && bmp[2240+8+3] == 0xff &&
		bmp[2240+16+3] == 0xff && bmp[2240+24+4] == 0xff && bmp[2240+24+3] == 0)
	// a line after FLine is not a fast one, and both draw the same pixels
	gfx.Clear()
	gfx.FLine(3, 100, 300, 120)
	n := bits()
	gfx.Pen = 0
	gfx.Line(3, 100, 300, 120)
	check(13, n == 298 && bits() == 0)
	gfx.Pen = 1
	// 14: shapes at the edges of the screen; empty rectangles are nothing
	gfx.Clear()
	gfx.Line(0, 20, 30, 20)
	gfx.Line(310, 190, 319, 199)
	gfx.Rect(0, 100, 15, 10)
	gfx.Circle(5, 5, 5)
	gfx.FillRect(0, 150, 0, 3)
	gfx.FillRect(8, 160, 4, 0)
	gfx.Rect(0, 170, 0, 5)
	check(14, gfx.Point(0, 20) && gfx.Point(30, 20) && !gfx.Point(31, 20) && gfx.Point(319, 199) &&
		gfx.Point(14, 100) && gfx.Point(14, 105) && gfx.Point(0, 109) && gfx.Point(0, 105) && !gfx.Point(1, 105) &&
		gfx.Point(10, 5) && !gfx.Point(0, 150) && !gfx.Point(8, 160) && !gfx.Point(0, 170) &&
		gfx.Point(5, 0) && gfx.Point(0, 5) && !gfx.Point(0, 0) && !gfx.Point(320, 0) && !gfx.Point(0, 200))
}

func multicolor() {
	// 15: multicolour
	gfx.Multicolor(hw.Black, hw.Red, hw.Green, hw.Blue)
	gfx.Pen = 1
	gfx.Plot(1, 0)
	check(15, bmp[0] == 0x10 && mtx[0] == 0x25 && mtx[999] == 0x25 && hw.ColorRAM[0]&15 == hw.Blue && hw.ColorRAM[999]&15 == hw.Blue &&
		gfx.Point(1, 0) && !gfx.Point(0, 0) && !gfx.Point(160, 0))
	// 16-17: multicolour areas and lines, two bits per pixel
	gfx.Pen = 3
	gfx.FillRect(2, 16, 3, 1)
	gfx.Pen = 2
	gfx.Line(3, 24, 0, 24)
	gfx.Line(0, 32, 3, 35)
	check(16, bmp[640] == 0x0f && bmp[648] == 0xc0 && bmp[960] == 0xaa &&
		bmp[1280] == 0x80 && bmp[1281] == 0x20 && bmp[1282] == 0x08 && bmp[1283] == 0x02)
	gfx.Pen = 1
	gfx.Line(159, 199, 150, 190)
	gfx.Circle(80, 100, 10)
	gfx.Line(0, 8, 4, 8)
	check(17, bmp[7999] == 0x01 && bmp[7360+296+6] == 0x04 && bmp[320*12+176+4] == 0x04 && bmp[320] == 0x55 && bmp[328] == 0x40)
	// fast lines, rectangles, HLine and VLine in multicolour
	gfx.Clear()
	gfx.Pen = 3
	gfx.FLine(0, 0, 31, 2)
	gfx.Pen = 2
	gfx.HLine(8, 4, 8)
	gfx.VLine(1, 16, 17)
	gfx.Rect(4, 24, 4, 3)
	check(17, bmp[0] == 0xff && bmp[8] == 0xff && bmp[16+1] == 0xff && bmp[40+1] == 0xff && bmp[48+2] == 0xff && bmp[56+2] == 0xff &&
		bmp[320+8] == 0xaa && bmp[320+16] == 0x80 && bmp[640] == 0x20 && bmp[641] == 0x20 && bmp[642] == 0 &&
		bmp[960+8] == 0xaa && bmp[960+9] == 0x82 && bmp[960+10] == 0xaa && bmp[960+11] == 0)
}

func double() {
	// 18-25: double buffering: what is drawn goes to the second bitmap
	// ($A000) and is not on the screen; Flip shows it (bank 2, matrix at
	// $8000) and drawing goes to the first again; at the end the first is
	// shown
	gfx.Hires(hw.White, hw.Black)
	gfx.Plot(0, 0)
	gfx.DoubleBuffer()
	check(18, bmp[0] == 0x80 && bmp2[0] == 0 && !gfx.Point(0, 0))
	gfx.Line(8, 0, 15, 0)
	gfx.Plot(319, 199)
	check(19, bmp2[8] == 0xff && bmp[8] == 0 && gfx.Point(319, 199))
	check(20, bmp2[7999] == 0x01 && hw.VIC.Memory&0xfe == 0x08 && hw.CIA2.PRA&3 == 2)
	gfx.Flip()
	check(21, hw.VIC.Memory&0xfe == 0x08 && hw.CIA2.PRA&3 == 1 && gfx.Point(0, 0) && !gfx.Point(319, 199))
	gfx.Plot(1, 0)
	gfx.Clear()
	check(22, bmp[0] == 0 && bmp2[8] == 0xff)
	gfx.Flip()
	check(23, hw.VIC.Memory&0xfe == 0x08 && hw.CIA2.PRA&3 == 2 && gfx.Point(8, 0))
	// the colours of the hidden bitmap
	gfx.SetCellColors(1, 1, hw.Red, hw.Blue)
	check(23, mtx2[41] == 0x26 && mtx[41] == 0x10)
	gfx.SetColors(hw.Yellow, hw.Black)
	check(23, mtx2[41] == 0x70 && mtx2[999] == 0x70 && mtx[41] == 0x10 && mtx[999] == 0x10)
	gfx.Flip()
	gfx.SingleBuffer()
	gfx.Plot(2, 0)
	check(24, hw.VIC.Memory&0xfe == 0x08 && hw.CIA2.PRA&3 == 2 && bmp[0] == 0x20)
	// the BASIC ROM is back
	check(25, hw.CPUPort&7 == 7 && mtx[998] == 0x10)
	// 26: a mode function ends double buffering too
	gfx.DoubleBuffer()
	gfx.Plot(5, 5)
	check(26, hw.CPUPort&7 == 6 && bmp2[5] == 0x04)
	gfx.Hires(hw.White, hw.Black)
	gfx.Plot(5, 5)
	check(26, hw.CPUPort&7 == 7 && bmp[5] == 0x04 && hw.CIA2.PRA&3 == 2)
}

func koala() {
	// 29: a Koala picture (at $8000, with RAM in place of the BASIC ROM:
	// load address, bitmap, colour matrix, colour RAM, background), and
	// drawing on it
	hw.CPUPort = hw.NoBASIC
	mem.Fill(0x8000, 10003, 0)
	pic := mem.Bytes(0x8000, 10003)
	pic[2], pic[8001] = 0x1b, 0xe4
	pic[8002], pic[9001] = 0x12, 0x34
	pic[9002], pic[10001] = 5, 7
	pic[10002] = hw.Cyan
	shown := gfx.ShowKoala(pic)
	gfx.Pen = 3
	gfx.Plot(159, 199)
	check(29, shown && bmp[0] == 0x1b && bmp[1] == 0 && bmp[7999] == 0xe7 && mtx[0] == 0x12 && mtx[999] == 0x34 &&
		hw.ColorRAM[0]&15 == 5 && hw.ColorRAM[999]&15 == 7 && hw.VIC.Background[0]&15 == hw.Cyan &&
		hw.VIC.Control2&0x10 != 0 && hw.VIC.Control1&0x20 != 0 && !gfx.ShowKoala(pic[:10002]))
	hw.CPUPort = hw.AllROMs
	// (the colours of the text screen again)
	hw.VIC.Background[0] = hw.Blue
	mem.Fill(0xd800, 1000, hw.LightBlue)
	gfx.Hires(hw.White, hw.Black)
}

func main() {
	unclipped.Use()
	hires()
	multicolor()
	double()
	koala()
	// 27-28: the VIC is in bitmap mode, bank 1; then the text screen
	check(27, hw.VIC.Control1&0x20 != 0 && hw.VIC.Control2&0x10 == 0 && hw.CIA2.PRA&3 == 2 && hw.VIC.Memory&0xfe == 0x08)
	gfx.Text()
	check(28, hw.VIC.Control1&0x20 == 0 && hw.CIA2.PRA&3 == 3 && hw.VIC.Memory&0xfe == 0x14)
	for i := byte(0); i < nfails; i++ {
		print("FAIL ", fails[i], "\n")
	}
	if nfails == 0 {
		hw.VIC.Border = hw.Green
	} else {
		hw.VIC.Border = hw.Red
	}
}
