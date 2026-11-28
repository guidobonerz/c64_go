//go:build !c64

package text

import "github.com/guidobonerz/c64_go/c64/mem"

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

func PutChar(col, row, code, color byte) {
	off := uintptr(rowOffset[row] + uint16(col))
	mem.Poke(ScreenAddr+off, code)
	mem.Poke(colorAddr+off, color)
}

func PutString(col, row byte, s string, color byte) {
	off := uintptr(rowOffset[row] + uint16(col))
	for i := 0; i < len(s); i++ {
		mem.Poke(ScreenAddr+off, ScreenCode(s[i]))
		mem.Poke(colorAddr+off, color)
		off++
	}
}

func PutCodes(col, row byte, codes []byte, color byte) {
	off := uintptr(rowOffset[row] + uint16(col))
	for _, c := range codes {
		mem.Poke(ScreenAddr+off, c)
		mem.Poke(colorAddr+off, color)
		off++
	}
}

func Fill(code, color byte) { FillRect(0, 0, Width, Height, code, color) }

func FillRect(col, row, w, h, code, color byte) {
	for y := row; y < row+h; y++ {
		off := uintptr(rowOffset[y] + uint16(col))
		mem.Fill(ScreenAddr+off, uint16(w), code)
		mem.Fill(colorAddr+off, uint16(w), color)
	}
}
