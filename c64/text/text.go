// Package text works with the 40x25 character screen: printing through
// the KERNAL (with the cursor), writing screen codes and colours directly,
// colours, scrolling and character sets.
//
// String literals are PETSCII already (the compiler converts them), so
// Print sends them as they are and PutString only turns PETSCII into
// screen codes. The routines that write into the screen and colour memory
// are assembly (text.rat).
package text

import (
	"unsafe"

	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/kernal"
	"github.com/guidobonerz/c64_go/c64/mem"
	"github.com/guidobonerz/c64_go/c64/sys"
)

// Screen size.
const (
	Width  = 40
	Height = 25
)

// ScreenAddr is the address of the screen in use (see SetScreenAddr).
var ScreenAddr uintptr = 0x0400

const colorAddr = 0xd800

// rowOffset is row*40 (also used by text.rat).
var rowOffset = [Height]uint16{
	0, 40, 80, 120, 160, 200, 240, 280, 320, 360,
	400, 440, 480, 520, 560, 600, 640, 680, 720, 760,
	800, 840, 880, 920, 960,
}

// colorCodes are the PETSCII codes that select the 16 colours in Chrout.
var colorCodes = [16]byte{144, 5, 28, 159, 156, 30, 31, 158, 129, 149, 150, 151, 152, 153, 154, 155}

// lower is set while the lower/upper case character set is selected.
var lower bool

// Print writes s at the cursor (PETSCII, through the KERNAL).
func Print(s string) { print(s) }

// Println writes s and a line break.
func Println(s string) {
	print(s)
	kernal.Chrout(kernal.Return)
}

// PrintBytes writes PETSCII bytes at the cursor, for example a file name
// read from disk.
func PrintBytes(b []byte) { print(string(b)) }

// PrintUint writes n in decimal.
func PrintUint(n uint16) { print(n) }

// PrintInt writes n in decimal.
func PrintInt(n int16) { print(n) }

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
func Lowercase() {
	lower = true
	kernal.Chrout(kernal.Lowercase)
}

// Uppercase switches to the upper case/graphics character set.
func Uppercase() {
	lower = false
	kernal.Chrout(kernal.Uppercase)
}

// IsLowercase reports whether the lower/upper case character set is
// selected (see Lowercase).
func IsLowercase() bool { return lower }

// Petscii converts an ASCII character (from a file or a network, not from
// a string literal: those are PETSCII already) to PETSCII for the current
// character set.
func Petscii(c byte) byte {
	if c == 10 {
		return kernal.Return
	}
	if c >= 0x61 && c <= 0x7a {
		return c - 0x20
	}
	if lower && c >= 0x41 && c <= 0x5a {
		return c + 0x80
	}
	return c
}

// ScreenCodes converts the PETSCII string s to screen codes in dst and
// returns the number of bytes written (the shorter of the two lengths, at
// most 255). Convert a text once and write it with PutCodes when
// PutString would convert it again and again.
func ScreenCodes(dst []byte, s string) byte {
	n := byte(len(s))
	if len(dst) < len(s) {
		n = byte(len(dst))
	}
	for i := byte(0); i < n; i++ {
		dst[i] = ScreenCode(s[i])
	}
	return n
}

// Offset returns the screen offset of a position.
func Offset(col, row byte) uint16 { return rowOffset[row] + uint16(col) }

// ScrollUp moves the screen up one line and fills the last line.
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

// CopyCharROM copies a character set of the ROM (2048 bytes: 256
// characters of 8 bytes) to dst: the upper case/graphics set, or with
// lowercase the lower/upper case set. Change characters there with
// DefineChar and select the copy with SetCharset. Interrupts are off
// while it copies.
func CopyCharROM(dst uintptr, lowercase bool) {
	src := uintptr(0xd000)
	if lowercase {
		src = 0xd800
	}
	state := sys.DisableInterrupts()
	port := hw.CPUPort
	hw.CPUPort = port &^ 4 // the character ROM in place of the I/O area
	mem.Copy(dst, src, 2048)
	hw.CPUPort = port
	sys.RestoreInterrupts(state)
}

// DefineChar copies the 8 bytes of one character (one byte per pixel row,
// the top row first) into the character set at charset.
func DefineChar(charset uintptr, code byte, rows *[8]byte) {
	mem.Copy(charset+uintptr(code)*8, uintptr(unsafe.Pointer(rows)), 8)
}
