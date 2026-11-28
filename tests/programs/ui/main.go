// Test of c64/ui: boxes are drawn and the screen and colour memory are
// read back. Border green when all checks pass; a failing check prints
// its number.
package main

import (
	"github.com/guidobonerz/c64_go/c64/conv"
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/mem"
	"github.com/guidobonerz/c64_go/c64/text"
	"github.com/guidobonerz/c64_go/c64/ui"
)

var failed bool
var fails [8]byte
var nfails byte

func check(n byte, ok bool) {
	if !ok {
		failed = true
		if nfails < 8 {
			fails[nfails] = n
			nfails++
		}
	}
}

func scr(col, row byte) byte {
	return mem.Peek(0x0400 + uintptr(row)*40 + uintptr(col))
}

func col(col, row byte) byte {
	return mem.Peek(0xd800+uintptr(row)*40+uintptr(col)) & 15
}

var b conv.Buf

func main() {
	text.Fill(0x2e, hw.Blue) // dots everywhere

	// 1-4: a square frame: corners, lines, colour, the inside stays
	ui.Frame(2, 1, 6, 4, ui.Square, hw.White)
	check(1, scr(2, 1) == 0x70 && scr(7, 1) == 0x6e && scr(2, 4) == 0x6d && scr(7, 4) == 0x7d)
	check(2, scr(3, 1) == 0x40 && scr(6, 1) == 0x40 && scr(3, 4) == 0x40 && scr(6, 4) == 0x40)
	check(3, scr(2, 2) == 0x5d && scr(7, 2) == 0x5d && scr(2, 3) == 0x5d && scr(7, 3) == 0x5d)
	check(4, scr(3, 2) == 0x2e && scr(6, 3) == 0x2e && col(2, 1) == 1 && col(7, 4) == 1 && col(3, 2) == 6)
	// 5: nothing outside
	check(5, scr(1, 1) == 0x2e && scr(8, 1) == 0x2e && scr(2, 0) == 0x2e && scr(2, 5) == 0x2e && scr(8, 4) == 0x2e)

	// 6-7: a round panel: corners, the inside is cleared in the colour
	ui.Panel(10, 1, 5, 5, ui.Round, hw.Yellow)
	check(6, scr(10, 1) == 0x55 && scr(14, 1) == 0x49 && scr(10, 5) == 0x4a && scr(14, 5) == 0x4b)
	check(7, scr(11, 2) == 0x20 && scr(13, 4) == 0x20 && col(12, 3) == 7 && scr(15, 3) == 0x2e)

	// 8-9: a title, from the third column; the line goes on after it
	ui.TitledFrame(20, 1, 12, 3, ui.Square, hw.Cyan, "HI 1")
	check(8, scr(20, 1) == 0x70 && scr(21, 1) == 0x40 && scr(22, 1) == 0x08 && scr(23, 1) == 0x09)
	check(9, scr(24, 1) == 0x20 && scr(25, 1) == 0x31 && scr(26, 1) == 0x40 && scr(31, 1) == 0x6e)
	// 10: a title that is too long is cut off: w - 4 characters
	ui.TitledPanel(20, 5, 7, 3, ui.Round, hw.Green, "ABCDEFG")
	check(10, scr(22, 5) == 0x01 && scr(24, 5) == 0x03 && scr(25, 5) == 0x40 && scr(26, 5) == 0x49)
	// 11: no room for a title: only the box
	ui.TitledFrame(30, 5, 4, 2, ui.Square, hw.Green, "AB")
	check(11, scr(30, 5) == 0x70 && scr(31, 5) == 0x40 && scr(32, 5) == 0x40 && scr(33, 5) == 0x6e && scr(30, 6) == 0x6d)

	// 12: the smallest box, 2 x 2
	ui.Frame(0, 10, 2, 2, ui.Round, hw.White)
	check(12, scr(0, 10) == 0x55 && scr(1, 10) == 0x49 && scr(0, 11) == 0x4a && scr(1, 11) == 0x4b)
	// 13: the whole screen
	ui.Frame(0, 0, 40, 25, ui.Square, hw.Red)
	check(13, scr(0, 0) == 0x70 && scr(39, 0) == 0x6e && scr(0, 24) == 0x6d && scr(39, 24) == 0x7d &&
		scr(0, 12) == 0x5d && scr(39, 12) == 0x5d && scr(20, 24) == 0x40 && col(39, 24) == 2)
	// 14: too small or off the screen: nothing is drawn
	text.Fill(0x2e, hw.Blue)
	ui.Frame(5, 5, 1, 5, ui.Square, hw.White)
	ui.Frame(5, 5, 5, 1, ui.Square, hw.White)
	ui.Frame(36, 5, 5, 3, ui.Square, hw.White)
	ui.Frame(5, 23, 5, 3, ui.Square, hw.White)
	ui.Frame(200, 5, 100, 3, ui.Square, hw.White)
	clean := true
	for i := range hw.Screen {
		if hw.Screen[i] != 0x2e {
			clean = false
		}
	}
	check(14, clean)
	// 15: the last column and row are reachable
	ui.Frame(37, 22, 3, 3, ui.Square, hw.White)
	check(15, scr(37, 22) == 0x70 && scr(39, 24) == 0x7d && scr(38, 23) == 0x2e)

	// 16: a panel on another screen (text.SetScreenAddr): the box follows
	// the screen of package text, the colours stay in the colour RAM
	mem.Fill(0xc000, 1000, 0x2e)
	text.ScreenAddr = 0xc000
	ui.TitledPanel(1, 1, 8, 3, ui.Round, hw.Purple, "AB")
	text.ScreenAddr = 0x0400
	check(16, mem.Peek(0xc000+41) == 0x55 && mem.Peek(0xc000+43) == 0x01 && mem.Peek(0xc000+82) == 0x20 &&
		mem.Peek(0xc000+128) == 0x4b && scr(1, 1) == 0x2e && col(1, 1) == 4)

	// 17-19: numbers as text (c64/conv)
	b.Dec(0)
	b.Byte(' ')
	b.Dec(7)
	b.Byte(' ')
	b.Dec(10)
	b.Byte(' ')
	b.Dec(99)
	b.Byte(' ')
	b.Dec(100)
	b.Byte(' ')
	b.Dec(999)
	b.Byte(' ')
	b.Dec(1000)
	b.Byte(' ')
	b.Dec(9999)
	check(17, b.String() == "0 7 10 99 100 999 1000 9999")
	b.Reset()
	b.Dec(10000)
	b.Byte(' ')
	b.Dec(10010)
	b.Byte(' ')
	b.Dec(12345)
	b.Byte(' ')
	b.Dec(40000)
	b.Byte(' ')
	b.Dec(60009)
	b.Byte(' ')
	b.Dec(65535)
	check(18, b.String() == "10000 10010 12345 40000 60009 65535")
	b.Reset()
	b.Dec(255)
	b.Byte(' ')
	b.Int(-128)
	b.Byte(' ')
	b.Int(-32768)
	b.Byte(' ')
	b.Int(32767)
	b.Byte(' ')
	b.Int(-1)
	check(19, b.String() == "255 -128 -32768 32767 -1")

	text.Locate(0, 12)
	if failed {
		for i := byte(0); i < nfails; i++ {
			print("FAIL ", fails[i], "\n")
		}
		hw.VIC.Border = hw.Red
	} else {
		print("ALL OK")
		hw.VIC.Border = hw.Green
	}
	for {
	}
}
