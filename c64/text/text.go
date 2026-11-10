// Package text works with the 40x25 character screen: printing through
// the KERNAL (with the cursor), writing screen codes and colours directly,
// colours, scrolling and character sets.
package text

import (
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/kernal"
	"github.com/guidobonerz/c64_go/c64/mem"
)

// Screen size.
const (
	Width  = 40
	Height = 25
)

// ScreenAddr is the address of the screen in use (see SetScreenAddr).
var ScreenAddr uintptr = 0x0400

const colorAddr = 0xd800

// rowOffset is row*40.
var rowOffset = [Height]uint16{
	0, 40, 80, 120, 160, 200, 240, 280, 320, 360,
	400, 440, 480, 520, 560, 600, 640, 680, 720, 760,
	800, 840, 880, 920, 960,
}

// colorCodes are the PETSCII codes that select the 16 colours in Chrout.
var colorCodes = [16]byte{144, 5, 28, 159, 156, 30, 31, 158, 129, 149, 150, 151, 152, 153, 154, 155}

// Print writes s at the cursor (PETSCII, through the KERNAL).
func Print(s string) { kernal.Print(s) }

// Println writes s and a line break.
func Println(s string) {
	kernal.Print(s)
	kernal.Chrout(kernal.Return)
}

// PrintUint writes n in decimal.
func PrintUint(n uint16) {
	var buf [5]byte
	i := 5
	for {
		i--
		buf[i] = byte(n%10) + '0'
		n /= 10
		if n == 0 {
			break
		}
	}
	for ; i < 5; i++ {
		kernal.Chrout(buf[i])
	}
}

// PrintInt writes n in decimal.
func PrintInt(n int16) {
	if n < 0 {
		kernal.Chrout('-')
		PrintUint(uint16(-n))
		return
	}
	PrintUint(uint16(n))
}

const hexDigits = "0123456789ABCDEF"

// PrintHex writes n as four hex digits.
func PrintHex(n uint16) {
	for s := 12; s >= 0; s -= 4 {
		kernal.Chrout(hexDigits[(n>>s)&15])
	}
}

// Clear clears the screen and homes the cursor.
func Clear() { kernal.Chrout(kernal.Clear) }

// Locate moves the cursor.
func Locate(col, row byte) { kernal.Plot(row, col) }

// SetColor sets the colour of the text printed from now on.
func SetColor(c byte) { kernal.Chrout(colorCodes[c&15]) }

// Colors sets the border and background colours.
func Colors(border, background byte) {
	hw.VIC.Border = border
	hw.VIC.Background[0] = background
}

// Lowercase switches to the lower/upper case character set.
func Lowercase() { kernal.Chrout(kernal.Lowercase) }

// Uppercase switches to the upper case/graphics character set.
func Uppercase() { kernal.Chrout(kernal.Uppercase) }

// ScreenCode converts a PETSCII character to a screen code.
func ScreenCode(c byte) byte {
	switch {
	case c < 0x20:
		return c + 0x80
	case c < 0x40:
		return c
	case c < 0x60:
		return c - 0x40
	case c < 0x80:
		return c - 0x20
	case c < 0xa0:
		return c + 0x40
	case c < 0xc0:
		return c - 0x40
	case c == 0xff:
		return 0x5e
	}
	return c - 0x80
}

// Offset returns the screen offset of a position.
func Offset(col, row byte) uint16 { return rowOffset[row] + uint16(col) }

// PutChar writes a screen code and its colour.
func PutChar(col, row, code, color byte) {
	off := uintptr(rowOffset[row] + uint16(col))
	mem.Poke(ScreenAddr+off, code)
	mem.Poke(colorAddr+off, color)
}

// PutString writes s (PETSCII) at a position with a colour, without
// moving the cursor.
func PutString(col, row byte, s string, color byte) {
	off := uintptr(rowOffset[row] + uint16(col))
	scr := mem.Bytes(ScreenAddr+off, uint16(len(s)))
	col_ := mem.Bytes(colorAddr+off, uint16(len(s)))
	for i := 0; i < len(s); i++ {
		scr[i] = ScreenCode(s[i])
		col_[i] = color
	}
}

// Fill fills the whole screen with a screen code and colour.
func Fill(code, color byte) {
	mem.Fill(ScreenAddr, 1000, code)
	mem.Fill(colorAddr, 1000, color)
}

// FillRect fills a rectangle with a screen code and colour.
func FillRect(col, row, w, h, code, color byte) {
	for y := row; y < row+h; y++ {
		off := uintptr(rowOffset[y] + uint16(col))
		mem.Fill(ScreenAddr+off, uint16(w), code)
		mem.Fill(colorAddr+off, uint16(w), color)
	}
}

// ScrollUp moves the screen up one line and clears the last line.
func ScrollUp(fill, color byte) {
	mem.Copy(ScreenAddr, ScreenAddr+Width, 960)
	mem.Copy(colorAddr, colorAddr+Width, 960)
	mem.Fill(ScreenAddr+960, Width, fill)
	mem.Fill(colorAddr+960, Width, color)
}

// SetScreenAddr points the VIC (and this package) at another screen:
// addr must be a multiple of $400 inside the current VIC bank. The KERNAL
// is told as well ($0288), so printing goes there too.
func SetScreenAddr(addr uintptr) {
	ScreenAddr = addr
	hw.VIC.Memory = hw.VIC.Memory&0x0f | byte((addr&0x3c00)>>6)
	mem.Poke(0x0288, byte(addr>>8))
}

// SetCharset selects the character set at addr (a multiple of $800 inside
// the VIC bank; $1000 and $1800 are the ROM sets in banks 0 and 2).
func SetCharset(addr uintptr) {
	hw.VIC.Memory = hw.VIC.Memory&0xf1 | byte((addr&0x3800)>>10)
}
