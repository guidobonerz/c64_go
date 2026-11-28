// Scroller: a horizontal soft scroll. One text row moves left pixel by
// pixel; the rest of the screen stands still. RUN/STOP ends.
//
// How it works: the VIC can shift the whole picture 0-7 pixels to the
// right (XSCROLL, bits 0-2 of $D016). Each frame the shift goes down;
// when it would pass 0, the characters of the row move one column to the
// left, a new character enters at the right edge and the shift starts
// again at 7. The 38-column mode (bit 3 of $D016 clear) hides the columns
// where characters appear and disappear.
//
// Two raster interrupts limit this to the row of the scroller: the first
// one, above the row, sets the shift and 38 columns; the second one,
// below it, restores the normal 40 columns. The rows around the scroller
// are empty, so it does not matter on exactly which raster line the
// handlers act: each has some 50 lines until the next text.
package main

import (
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/irq"
	"github.com/guidobonerz/c64_go/c64/kernal"
	"github.com/guidobonerz/c64_go/c64/mem"
	"github.com/guidobonerz/c64_go/c64/text"
)

const (
	// row is the screen row of the scroller.
	row = 12
	// speed is the number of pixels per frame (1, 2 or 4).
	speed = 2
	// rowLine is the first raster line of the row: 50 + row * 8.
	rowLine = 50 + row*8

	// normal is $D016 without scrolling: 40 columns.
	normal = 0xc8
	// scrolling is $D016 for the scroller: 38 columns (bit 3 clear), plus
	// the shift.
	scrolling = 0xc0
)

// The text (PETSCII; each character becomes a screen code when it enters
// the screen).
const message = "HELLO FROM GO64 ON THE COMMODORE 64 ... " +
	"THIS TEXT MOVES WITH THE XSCROLL REGISTER OF THE VIC, SET IN A RASTER " +
	"INTERRUPT FOR THIS ONE ROW ... WRITTEN IN GO, COMPILED TO 6510 CODE " +
	"... PRESS RUN/STOP TO END ...          "

// The colours of the columns of the scroller.
var rainbow = [8]byte{
	hw.Red, hw.Orange, hw.Yellow, hw.LightGreen,
	hw.Cyan, hw.LightBlue, hw.Purple, hw.LightRed,
}

// xscroll is the current shift (0-7), read by the interrupt handler.
var xscroll byte = 7

// scrollOn runs above the scroller: shift the picture, 38 columns.
func scrollOn() { hw.VIC.Control2 = scrolling | xscroll }

// scrollOff runs below the scroller: back to the normal screen.
func scrollOff() { hw.VIC.Control2 = normal }

func main() {
	text.Colors(hw.Black, hw.Black)
	text.Clear()
	text.PutString(11, 4, "GO64 SOFT SCROLLER", hw.White)
	text.PutString(9, 20, "PRESS RUN/STOP TO END", hw.Grey)

	// The row of the scroller: empty, in rainbow colours.
	line := text.ScreenAddr + uintptr(text.Offset(0, row))
	for col := byte(0); col < text.Width; col++ {
		text.PutChar(col, row, ' ', rainbow[col/5])
	}

	// Below the title (row 4), and just below the scroller.
	irq.Add(rowLine-54, scrollOn)
	irq.Add(rowLine+10, scrollOff)

	next := uint16(0)
	for !kernal.Stop() {
		// Change things while the beam is below the scroller.
		hw.WaitFrame()
		x := xscroll
		if x >= speed {
			xscroll = x - speed
		} else {
			// One column to the left, a new character at the right edge.
			mem.Copy(line, line+1, text.Width-1)
			mem.Poke(line+text.Width-1, text.ScreenCode(message[next]))
			next++
			if next == uint16(len(message)) {
				next = 0
			}
			xscroll = x + 8 - speed
		}
	}

	irq.Stop()
	hw.VIC.Control2 = normal
	text.Clear()
}
