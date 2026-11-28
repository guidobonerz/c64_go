// Diagonal: the whole screen scrolls smoothly up and to the left over an
// endless pattern drawn with a custom character set. RUN/STOP ends.
//
// How it works:
//
//   - Custom characters. Twelve 8x8 characters (chars) are copied to a
//     character set at $3000, and the VIC is pointed at it ($D018).
//   - The world is a 16x8 tile of these characters (tile) that repeats
//     in both directions.
//   - Fine scroll. XSCROLL ($D016) and YSCROLL ($D011) shift the picture
//     0-7 pixels; both go down by one every frame, so the picture moves
//     one pixel left and one pixel up. The 38-column / 24-row modes hide
//     the edges where the picture is shifted in.
//   - Double buffering. After 8 frames the characters have to move by a
//     whole cell. Copying 1000 bytes in one frame would tear, so there
//     are two screens ($0400 and $3C00): while one is shown and
//     fine-scrolled, the next position is built in the other one, a few
//     rows per frame, and then the VIC is switched to it ($D018) in the
//     border.
//   - Colours are fixed bands in the colour RAM, which is not scrolled:
//     the pattern moves through them.
package main

import (
	"unsafe"

	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/kernal"
	"github.com/guidobonerz/c64_go/c64/mem"
	"github.com/guidobonerz/c64_go/c64/text"
)

// The memory the demo uses, placed (not loaded): the build fails if the
// program grows into it.

//c64:at $3000
var charset [2048]byte

//c64:at $3c00
var screenB [1000]byte

const (
	screenA = 0x0400
	// $D018: screen at $0400 / $3C00, character set at $3000.
	showA = 0x1c
	showB = 0xfc
	// $D018 at power-on: screen at $0400, the ROM character set.
	showDefault = 0x15

	tileW = 16
	tileH = 8
	// wide: a tile row repeated often enough to copy 40 columns from any
	// offset.
	wide = 40 + tileW
	// rowsPerFrame is the number of rows of the hidden screen built per
	// frame.
	rowsPerFrame = 7
)

// The custom characters, 8 bytes each (one byte per pixel row).
var chars = [12 * 8]byte{
	0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // 0: empty
	0xc0, 0xe0, 0x70, 0x38, 0x1c, 0x0e, 0x07, 0x03, // 1: \
	0x03, 0x07, 0x0e, 0x1c, 0x38, 0x70, 0xe0, 0xc0, // 2: /
	0x18, 0x3c, 0x7e, 0xff, 0xff, 0x7e, 0x3c, 0x18, // 3: diamond
	0x00, 0x00, 0x18, 0x3c, 0x3c, 0x18, 0x00, 0x00, // 4: dot
	0x3c, 0x66, 0xc3, 0xc3, 0xc3, 0xc3, 0x66, 0x3c, // 5: ring
	0x7c, 0xc6, 0xc0, 0xce, 0xc6, 0xc6, 0x7c, 0x00, // 6: G
	0x7c, 0xc6, 0xc6, 0xc6, 0xc6, 0xc6, 0x7c, 0x00, // 7: O
	0x3c, 0x60, 0xc0, 0xfc, 0xc6, 0xc6, 0x7c, 0x00, // 8: 6
	0x1c, 0x3c, 0x6c, 0xcc, 0xfe, 0x0c, 0x0c, 0x00, // 9: 4
	0xfe, 0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x00, // 10: T (not used)
	0x7c, 0xc6, 0xc0, 0x7c, 0x06, 0xc6, 0x7c, 0x00, // 11: S (not used)
}

// The tile as text, its eight rows of 16 characters one after the other;
// code turns each character into a character number.
const tile = "GO64      /\\    " +
	"         /  \\   " +
	"  .     /  # \\  " +
	"        \\    /  " +
	"   @     \\  /   " +
	"          \\/    " +
	" #     .        " +
	"            @   "

func code(c byte) byte {
	switch c {
	case '\\':
		return 1
	case '/':
		return 2
	case '#':
		return 3
	case '.':
		return 4
	case '@':
		return 5
	case 'G':
		return 6
	case 'O':
		return 7
	case '6':
		return 8
	case '4':
		return 9
	}
	return 0
}

// The colour bands, top to bottom.
var bands = [5]byte{hw.LightRed, hw.Yellow, hw.LightGreen, hw.Cyan, hw.LightBlue}

// rows has each tile row as character numbers, repeated to wide columns.
var rows [tileH * wide]byte

// rowAddr is the address of each row of rows.
var rowAddr [tileH]uintptr

// setup copies the custom characters into the character set and prepares
// the tile rows and the colours.
func setup() {
	mem.Copy(uintptr(unsafe.Pointer(&charset)), uintptr(unsafe.Pointer(&chars)), 12*8)
	a := uintptr(unsafe.Pointer(&rows))
	p := uint16(0)
	for r := byte(0); r < tileH; r++ {
		rowAddr[r] = a
		for i := byte(0); i < wide; i++ {
			rows[p] = code(tile[uint16(r)*tileW+uint16(i&(tileW-1))])
			p++
		}
		a += wide
	}
	// colour RAM: bands of five rows
	c := uintptr(0xd800)
	for row := byte(0); row < text.Height; row++ {
		mem.Fill(c, text.Width, bands[row/5])
		c += text.Width
	}
}

// build fills rows first..first+count-1 of the screen at screen for the
// world position (ox, oy): row y shows tile row oy+y from column ox on.
func build(screen uintptr, ox, oy, first, count byte) {
	dst := screen + uintptr(text.Offset(0, first))
	for y := first; y < first+count; y++ {
		mem.Copy(dst, rowAddr[(oy+y)&(tileH-1)]+uintptr(ox), text.Width)
		dst += text.Width
	}
}

func main() {
	text.Colors(hw.Black, hw.Black)
	setup()
	build(screenA, 0, 0, 0, text.Height)

	ox, oy := byte(0), byte(0) // world position of the visible screen
	fine := byte(7)            // the pixel shift, 7 down to 0
	aVisible := true
	built := byte(0) // rows of the hidden screen that are ready
	hw.VIC.Memory = showA

	for !kernal.Stop() {
		hw.WaitFrame()
		// In the border: the next pixel position, or the next screen.
		if fine == 0 {
			fine = 7
			aVisible = !aVisible
			if aVisible {
				hw.VIC.Memory = showA
			} else {
				hw.VIC.Memory = showB
			}
			ox = (ox + 1) & (tileW - 1)
			oy = (oy + 1) & (tileH - 1)
			built = 0
		} else {
			fine--
		}
		hw.VIC.Control2 = 0xc0 | fine // 38 columns, XSCROLL
		hw.VIC.Control1 = 0x10 | fine // screen on, 24 rows, YSCROLL

		// Build a part of the hidden screen: one cell further.
		if built < text.Height {
			hidden := uintptr(screenA)
			if aVisible {
				hidden = uintptr(unsafe.Pointer(&screenB))
			}
			count := byte(text.Height) - built
			if count > rowsPerFrame {
				count = rowsPerFrame
			}
			build(hidden, (ox+1)&(tileW-1), (oy+1)&(tileH-1), built, count)
			built += count
		}
	}

	hw.VIC.Control1 = 0x1b
	hw.VIC.Control2 = 0xc8
	hw.VIC.Memory = showDefault
	text.Clear()
}
