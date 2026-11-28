// A Julia set
//
// Every point of the picture is the start z of a series with the same c
// (-0.8 + 0.156i).
//
// The numbers are fixed point: 16 bits with 11 bits behind the point
// (1.0 is 2048), products in 32 bits. A point belongs to the set if
// z = z*z + c stays inside the circle of radius 2 for 24 rounds; the
// picture shows after how many rounds it left. A key ends the program.
//
// This is the multicolour variant: the bitmap, 160 x 200 pixels in four
// colours. The example julia draws the same picture on the text screen.
package main

import (
	"github.com/guidobonerz/c64_go/c64/gfx"
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/kernal"
	"github.com/guidobonerz/c64_go/c64/text"
)

const (
	// maxIter is the number of rounds after which a point counts as
	// inside.
	maxIter = 24
	// one is 1.0 in fixed point.
	one = 1 << 11

	// The size of the picture and the part of the plane it shows: the
	// top left corner and the steps per pixel.
	width  = 160
	height = 200
	left   = -3260
	upper  = -2488
	stepX  = 41
	stepY  = 25

	// The constant of the set: -0.8 + 0.156i.
	cRe = -1638
	cIm = 319
)

// rounds returns the number of rounds that z = z*z + c takes to leave the
// circle of radius 2, starting at z = (x, y); maxIter if it stays.
func rounds(cx, cy, x, y int16) byte {
	n := byte(0)
	for n < maxIter {
		x2 := (int32(x) * int32(x)) >> 11
		y2 := (int32(y) * int32(y)) >> 11
		if x2+y2 > 4*one {
			break
		}
		xy := (int32(x) * int32(y)) >> 10
		x = int16(x2-y2) + cx
		y = int16(xy) + cy
		n++
	}
	return n
}

// draw draws the picture.
func draw() {
	gfx.Multicolor(hw.Black, hw.Blue, hw.LightBlue, hw.White)
	py := int16(upper)
	for row := byte(0); row < height; row++ {
		px := int16(left)
		for col := byte(0); col < width; col++ {
			n := rounds(cRe, cIm, px, py)
			if n < maxIter {
				gfx.Pen = n%3 + 1
				gfx.Plot(int16(col), int16(row))
			}
			px += stepX
		}
		py += stepY
	}
}

func main() {
	text.Colors(hw.Black, hw.Black)
	draw()
	for kernal.Getin() == 0 {
	}
	gfx.Text()
	text.SetColor(hw.LightBlue)
	text.Clear()
}
