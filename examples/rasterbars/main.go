// Raster bars: three colour bars swing up and down behind the text, with
// clean edges over the whole width of the screen. RUN/STOP ends.
//
// How it works: the VIC has one border and one background colour. To get
// a different colour on every raster line, both registers are written
// once per line, while the beam is outside the visible picture. That
// takes exact timing, cycle by cycle, which only assembly can give:
// raster.rat has a stable raster interrupt that copies one byte of a
// colour table to $D020 and $D021 on each of 96 lines.
//
// Go does the rest. Once per frame, when the bars have been drawn, it
// builds the table for the next frame: all black, then the three bars at
// their positions on a sine curve.
package main

import (
	"unsafe"

	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/kernal"
	"github.com/guidobonerz/c64_go/c64/mem"
	"github.com/guidobonerz/c64_go/c64/text"
)

const (
	// lines is the number of raster lines with bars (RASTER_LINES in
	// raster.rat), from line 99.
	lines = 96
	// bar is the height of a bar in raster lines.
	bar = 11
)

// The colours of the three bars, from the top edge to the bottom edge.
var bars = [3 * bar]byte{
	// brown, red, orange, light red, yellow, white, and back
	9, 2, 8, 10, 7, 1, 7, 10, 8, 2, 9,
	// dark grey, green, cyan, light green, white, and back
	11, 5, 5, 3, 13, 1, 13, 3, 5, 5, 11,
	// blue, purple, light blue, cyan, white, and back
	6, 4, 14, 14, 3, 1, 3, 14, 14, 4, 6,
}

// The top line of a bar over time: a sine curve from 0 to lines-bar.
var sine = [64]byte{
	42, 47, 51, 55, 59, 63, 66, 69, 73, 75, 78, 80, 82, 83, 84, 85, 85, 85, 84, 83, 82, 80, 78,
	75, 73, 69, 66, 63, 59, 55, 51, 47, 43, 38, 34, 30, 26, 22, 19, 16, 12, 10, 7, 5, 3, 2, 1, 0,
	0, 0, 1, 2, 3, 5, 7, 10, 12, 16, 19, 22, 26, 30, 34, 38,
}

func main() {
	text.Colors(hw.Black, hw.Black)
	text.Clear()
	text.PutString(11, 2, "GO64 RASTER BARS", hw.White)
	text.PutString(4, 11, "ONE COLOUR PER RASTER LINE, WITH", hw.White)
	text.PutString(4, 13, "A STABLE RASTER INTERRUPT", hw.White)
	text.PutString(9, 22, "PRESS RUN/STOP TO END", hw.Grey)

	table := rasterColors()
	colors := uintptr(unsafe.Pointer(&bars))
	rasterStart()

	phase := byte(0)
	for !kernal.Stop() {
		// The beam is below the bars: time to build the next frame.
		// It has to be done before the beam is back at the bars, so the
		// bytes are moved by the fill and copy routines of the library.
		rasterWait()
		mem.Fill(table, lines, 0)
		at := phase
		src := colors
		for i := 0; i < 3; i++ {
			mem.Copy(table+uintptr(sine[at&63]), src, bar)
			src += bar
			at += 9
		}
		phase++
	}

	rasterStop()
	text.Clear()
}
