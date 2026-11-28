// The example drawing with its phases measured by the CIA 2 timers: prints
// the cycles instead of waiting for a key (bench/run.ps1).
package main

import (
	"github.com/guidobonerz/c64_go/c64/gfx"
	"github.com/guidobonerz/c64_go/c64/hw"
)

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
	hw.VIC.Border = hw.Black

	start()
	gfx.Hires(hw.LightGreen, hw.Black)
	setup := stop()

	start()
	for i := int16(0); i < 320; i += 16 {
		gfx.Line(i, 0, 319-i, 199)
	}
	lines := stop()

	start()
	gfx.Rect(40, 30, 240, 140)
	rect := stop()

	start()
	for r := int16(10); r <= 60; r += 10 {
		gfx.Circle(160, 100, r)
	}
	circles := stop()

	start()
	for c := byte(0); c < 40; c++ {
		gfx.SetCellColors(c, 24, c&15|1, hw.Black)
	}
	cells := stop()

	gfx.Text()
	println("SETUP", setup)
	println("LINES", lines)
	println("RECT", rect)
	println("CIRCLES", circles)
	println("CELLS", cells)
	println("TOTAL", setup+lines+rect+circles+cells)
}
