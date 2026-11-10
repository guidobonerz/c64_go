// Drawing: lines, rectangles and circles on the hires bitmap. Press a key
// to return to the text screen.
package main

import (
	"github.com/guidobonerz/c64_go/c64/gfx"
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/input"
)

func main() {
	hw.VIC.Border = hw.Black
	gfx.Hires(hw.LightGreen, hw.Black)
	for i := int16(0); i < 320; i += 16 {
		gfx.Line(i, 0, 319-i, 199)
	}
	gfx.Rect(40, 30, 240, 140)
	for r := int16(10); r <= 60; r += 10 {
		gfx.Circle(160, 100, r)
	}
	for c := byte(0); c < 40; c++ {
		gfx.SetCellColors(c, 24, c&15|1, hw.Black)
	}
	input.WaitKey()
	gfx.Text()
}
