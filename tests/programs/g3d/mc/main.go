// Test of c64/g3d in multicolour, in a program that has no hires mode:
// the edges on the multicolour bitmap and in a multicolour character set,
// and the drawing functions of c64/gfx there. Border green when all
// checks pass; the numbers of the failing checks are printed.
package main

import (
	"github.com/guidobonerz/c64_go/c64/g3d"
	"github.com/guidobonerz/c64_go/c64/gfx"
	"github.com/guidobonerz/c64_go/c64/hw"
)

//c64:at $6000
var bmp [8000]byte

//c64:at $4800
var cs [2048]byte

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

// A wire model of one edge, for the lines.
var wirePoints [2]g3d.Point
var wireShape = g3d.Shape{Vertices: [][3]int8{{0, 0, 0}, {0, 0, 0}}, Edges: [][4]byte{{0, 1, g3d.NoFace, g3d.NoFace}}}
var wire = g3d.View{Points: wirePoints[:]}

// The edge from (x0, y0) to (x1, y1) with a pen.
func edge(x0, y0, x1, y1 int16, pen byte) {
	wirePoints[0] = g3d.Point{X: x0, Y: y0}
	wirePoints[1] = g3d.Point{X: x1, Y: y1}
	gfx.Pen = pen
	wire.Draw(&wireShape)
}

var points [8]g3d.Point
var seen [6]byte
var view = g3d.View{Points: points[:], Seen: seen[:]}

func main() {
	// 1: in a character set: x is halved, so (0, 0)-(126, 0) is the top
	// line of 64 pixels, and a steep edge has a pixel on every line
	gfx.MulticolorChars(hw.Black, hw.Red, hw.Green, hw.Blue)
	edge(0, 0, 126, 0, 1)
	line := bits(cs[:]) == 64 && cs[0] == 0x55 && cs[15*8] == 0x55
	edge(0, 0, 126, 0, 0)
	edge(10, 0, 20, 31, 3)
	steep := bits(cs[:4*128]) == 64
	edge(10, 0, 20, 31, 0)
	check(1, line && steep && bits(cs[:]) == 0)
	// 2: an edge that leaves the square; the pixels of gfx
	edge(-30, 20, 300, 90, 2)
	gfx.Plot(63, 127)
	gfx.Plot(64, 127)
	check(2, bits(cs[:]) > 40 && cs[2047] == 0x02 && gfx.Point(63, 127) && !gfx.Point(62, 127))
	// 3: on the bitmap: the cube from the front is the front square, its
	// corners at (160 +- 55) / 2 and 100 +- 55
	gfx.Multicolor(hw.Black, hw.Red, hw.Green, hw.Blue)
	view.Project(&g3d.Cube, &g3d.Identity, 160, 100)
	gfx.Pen = 3
	view.Draw(&g3d.Cube)
	check(3, gfx.Point(52, 45) && gfx.Point(107, 155) && gfx.Point(80, 45) && gfx.Point(52, 100) &&
		!gfx.Point(80, 100) && !gfx.Point(51, 44) && bmp[5*320+14*8+5] == 0xff && bits(bmp[:]) == 2*(2*56+2*109))
	gfx.Pen = 0
	view.Draw(&g3d.Cube)
	check(4, bits(bmp[:]) == 0)
	// 5: lines, rectangles and circles of gfx in a program with multicolour
	// only
	gfx.Pen = 1
	gfx.Line(0, 199, 159, 0)
	gfx.Rect(10, 10, 20, 20)
	gfx.Circle(80, 100, 30)
	gfx.FLine(0, 0, 31, 2)
	check(5, gfx.Point(0, 199) && gfx.Point(159, 0) && gfx.Point(10, 10) && gfx.Point(29, 29) && !gfx.Point(30, 30) &&
		gfx.Point(110, 100) && gfx.Point(80, 70) && bmp[0] == 0x55 && bmp[16+1] == 0x55 && bmp[56+2] == 0x55)
	gfx.Text()
	for i := byte(0); i < nfails; i++ {
		print("FAIL ", fails[i], "\n")
	}
	if nfails == 0 {
		hw.VIC.Border = hw.Green
	} else {
		hw.VIC.Border = hw.Red
	}
}
