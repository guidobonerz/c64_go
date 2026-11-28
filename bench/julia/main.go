// The example julia with the work measured by the CIA 2 timers: prints the
// cycles and the sum of all rounds (bench/run.ps1).
package main

import (
	"github.com/guidobonerz/c64_go/c64/hw"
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

// draw draws the picture; the sum of the rounds of all points.
func draw() uint32 {
	sum := uint32(0)
	text.Fill(160, hw.Black)
	cell := uint16(0)
	py := int16(upper)
	for row := byte(0); row < height; row++ {
		px := int16(left)
		for col := byte(0); col < width; col++ {
			n := rounds(cRe, cIm, px, py)
			sum += uint32(n)
			if n < maxIter {
				hw.ColorRAM[cell] = n%15 + 1
			}
			cell++
			px += stepX
		}
		py += stepY
	}
	return sum
}

// CIA 2: timer A counts cycles, timer B its underflows.
func start() {
	hw.CIA2.CRA = 0
	hw.CIA2.CRB = 0
	hw.CIA2.TimerA = 0xffff
	hw.CIA2.TimerB = 0xffff
	hw.CIA2.CRB = 0x51
	hw.CIA2.CRA = 0x11
}

func stop() uint32 {
	hw.CIA2.CRA = 0
	a, b := hw.CIA2.TimerA, hw.CIA2.TimerB
	return uint32(^b)<<16 | uint32(^a)
}

func main() {
	text.Colors(hw.Black, hw.Black)
	start()
	sum := draw()
	time := stop()
	text.SetColor(hw.LightBlue)
	text.Clear()
	println("TIME", time)
	println("SUM", sum)
}
