//go:build !c64

package ui

import "github.com/guidobonerz/c64_go/c64/text"

// fill is the style bit that clears the inside.
const fill = 2

func Frame(col, row, w, h byte, border Border, color byte) {
	box(col, row, w, h, byte(border), color, "")
}

func Panel(col, row, w, h byte, border Border, color byte) {
	box(col, row, w, h, byte(border)|fill, color, "")
}

func TitledFrame(col, row, w, h byte, border Border, color byte, title string) {
	box(col, row, w, h, byte(border), color, title)
}

func TitledPanel(col, row, w, h byte, border Border, color byte, title string) {
	box(col, row, w, h, byte(border)|fill, color, title)
}

// box is the Go version of ui.rat for the host.
func box(col, row, w, h, style, color byte, title string) {
	if w < 2 || h < 2 || uint16(col)+uint16(w) > 40 || uint16(row)+uint16(h) > 25 {
		return
	}
	tl, tr, bl, br := byte(0x70), byte(0x6e), byte(0x6d), byte(0x7d)
	if style&1 != 0 {
		tl, tr, bl, br = 0x55, 0x49, 0x4a, 0x4b
	}
	right, bottom := col+w-1, row+h-1
	for x := col + 1; x < right; x++ {
		text.PutChar(x, row, 0x40, color)
		text.PutChar(x, bottom, 0x40, color)
	}
	for y := row + 1; y < bottom; y++ {
		text.PutChar(col, y, 0x5d, color)
		text.PutChar(right, y, 0x5d, color)
		if style&fill != 0 {
			for x := col + 1; x < right; x++ {
				text.PutChar(x, y, 0x20, color)
			}
		}
	}
	text.PutChar(col, row, tl, color)
	text.PutChar(right, row, tr, color)
	text.PutChar(col, bottom, bl, color)
	text.PutChar(right, bottom, br, color)
	for i := 0; i < len(title) && i+4 < int(w); i++ {
		text.PutChar(col+2+byte(i), row, text.ScreenCode(title[i]), color)
	}
}
