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
// The picture is drawn on the text screen: 40 x 25 cells of the reversed
// space in the 16 colours (PETSCII). The example julia_mc draws it on the
// multicolour bitmap.
package main

import (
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
	width  = 40
	height = 25
	left   = -3198
	upper  = -2400
	stepX  = 164
	stepY  = 200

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
	text.Fill(160, hw.Black)
	cell := uint16(0)
	py := int16(upper)
	for row := byte(0); row < height; row++ {
		px := int16(left)
		for col := byte(0); col < width; col++ {
			n := rounds(cRe, cIm, px, py)
			if n < maxIter {
				hw.ColorRAM[cell] = n%15 + 1
			}
			cell++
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
	text.SetColor(hw.LightBlue)
	text.Clear()
}
