// Library test, part 2: the text routines in assembly, conv, the raster
// beam, words in memory, machine code calls, sprites, sound and interrupt
// handlers that use the library. Border green when all checks pass; the
// numbers of the failing checks are printed.
package main

import (
	"github.com/guidobonerz/c64_go/c64/conv"
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/input"
	"github.com/guidobonerz/c64_go/c64/irq"
	"github.com/guidobonerz/c64_go/c64/kernal"
	"github.com/guidobonerz/c64_go/c64/mem"
	"github.com/guidobonerz/c64_go/c64/sound"
	"github.com/guidobonerz/c64_go/c64/sprite"
	"github.com/guidobonerz/c64_go/c64/sys"
	"github.com/guidobonerz/c64_go/c64/text"
)

var failed bool
var fails [10]byte
var nfails byte

func check(n byte, ok bool) {
	if !ok {
		failed = true
		if nfails < 10 {
			fails[nfails] = n
			nfails++
		}
	}
}

// screenIs reports whether the screen memory at addr shows s.
func screenIs(addr uintptr, s string) bool {
	for i := 0; i < len(s); i++ {
		if mem.Peek(addr+uintptr(i)) != text.ScreenCode(s[i]) {
			return false
		}
	}
	return true
}

func scr(col, row byte) byte { return hw.Screen[text.Offset(col, row)] }
func col(col, row byte) byte { return hw.ColorRAM[text.Offset(col, row)] & 15 }

func frames(n byte) {
	for ; n != 0; n-- {
		hw.WaitFrame()
	}
}

var codes = [3]byte{1, 2, 0x21}
var abc = [3]byte{0x41, 0x42, 0x43}
var buf [8]byte
var glyph = [8]byte{1, 2, 3, 4, 5, 6, 7, 8}
var b conv.Buf

var from, to [64]byte
var sizes = [7]byte{1, 2, 3, 11, 39, 40, 63}

var marks [8]byte
var markAt byte

// mark is an interrupt handler that uses the text routines (and with them
// the pointers the main program is using when the interrupt comes).
func mark() {
	marks[markAt&7]++
	markAt++
	text.PutChar(39, 0, markAt, hw.Red)
}

func testText() {
	// 1-2: printing through the KERNAL, the cursor
	text.Clear()
	text.Print("HI ")
	text.PrintUint(42)
	text.Print(" ")
	text.PrintInt(-7)
	text.Println("")
	text.PrintBytes(abc[:])
	check(1, screenIs(0x0400, "HI 42 -7 ") && screenIs(0x0428, "ABC "))
	text.Locate(5, 3)
	row, c := kernal.Cursor()
	check(2, row == 3 && c == 5 && text.Offset(39, 24) == 999)

	// 3-4: text, screen codes and single characters straight into the screen
	text.PutString(2, 10, "OK", hw.White)
	check(3, screenIs(0x0400+402, "OK") && mem.Peek(0xd800+403)&15 == 1 && scr(4, 10) == 0x20)
	text.PutCodes(37, 24, codes[:], hw.Red)
	text.PutChar(0, 23, 0x51, hw.Cyan)
	check(4, mem.Peek(0x07e5) == 1 && mem.Peek(0x07e7) == 0x21 && mem.Peek(0xdbe7)&15 == 2 &&
		scr(0, 23) == 0x51 && col(0, 23) == 3)

	// 5: PETSCII to screen codes, all ranges
	check(5, text.ScreenCode(0x41) == 1 && text.ScreenCode(0x5a) == 26 && text.ScreenCode(' ') == 32 &&
		text.ScreenCode('0') == 48 && text.ScreenCode(0x0d) == 0x8d && text.ScreenCode(0x61) == 0x41 &&
		text.ScreenCode(0x90) == 0xd0 && text.ScreenCode(0xa0) == 0x60 && text.ScreenCode(0xc1) == 0x41 &&
		text.ScreenCode(0xff) == 0x5e)
	// 6: ASCII to PETSCII in both character sets
	ok := text.Petscii(0x61) == 0x41 && text.Petscii(10) == 13 && text.Petscii(0x41) == 0x41 && !text.IsLowercase()
	text.Lowercase()
	ok = ok && text.IsLowercase() && text.Petscii(0x41) == 0xc1 && text.Petscii(0x7a) == 0x5a && hw.VIC.Memory&2 != 0
	text.Uppercase()
	check(6, ok && !text.IsLowercase() && hw.VIC.Memory&2 == 0)
	// 7: a string as screen codes
	n := text.ScreenCodes(buf[:], "AB1")
	ok = n == 3 && buf[0] == 1 && buf[1] == 2 && buf[2] == 0x31 && buf[3] == 0
	buf[2] = 0xee
	n = text.ScreenCodes(buf[:2], "ZZZ")
	check(7, ok && n == 2 && buf[0] == 26 && buf[1] == 26 && buf[2] == 0xee)

	// 8-10: fills
	text.Fill(0x2e, hw.Blue)
	ok = true
	for i := range hw.Screen {
		if hw.Screen[i] != 0x2e || hw.ColorRAM[i]&15 != hw.Blue {
			ok = false
		}
	}
	check(8, ok)
	text.FillRect(3, 2, 4, 3, 0x2a, hw.Yellow)
	check(9, scr(3, 2) == 0x2a && scr(6, 2) == 0x2a && scr(3, 4) == 0x2a && scr(6, 4) == 0x2a &&
		col(3, 2) == 7 && col(6, 4) == 7 && col(4, 3) == 7 &&
		scr(2, 2) == 0x2e && scr(7, 2) == 0x2e && scr(3, 1) == 0x2e && scr(3, 5) == 0x2e &&
		scr(7, 4) == 0x2e && col(7, 4) == 6 && col(3, 5) == 6 && col(2, 3) == 6)
	text.FillRect(10, 10, 0, 5, 0x2a, hw.Yellow)
	text.FillRect(10, 10, 5, 0, 0x2a, hw.Yellow)
	text.FillRect(39, 24, 1, 1, 0x2b, hw.Green)
	text.FillRect(0, 24, 39, 1, 0x2d, hw.Red)
	check(10, scr(10, 10) == 0x2e && scr(9, 10) == 0x2e && scr(39, 24) == 0x2b && col(39, 24) == 5 &&
		scr(38, 24) == 0x2d && scr(0, 24) == 0x2d && col(38, 24) == 2 && scr(39, 23) == 0x2e)

	// 11: scrolling
	text.PutChar(0, 1, 0x01, hw.White)
	text.PutChar(39, 24, 0x02, hw.White)
	text.ScrollUp(0x20, hw.Green)
	check(11, scr(0, 0) == 1 && col(0, 0) == 1 && scr(0, 1) == 0x2e && scr(39, 23) == 2 &&
		scr(0, 24) == 0x20 && scr(39, 24) == 0x20 && col(20, 24) == 5 && scr(3, 1) == 0x2a)

	// 12-13: character sets
	t0 := kernal.Jiffies()
	text.CopyCharROM(0xc800, false)
	ok = mem.Peek(0xc800) == 0x3c && mem.Peek(0xc808) == 0x18 && mem.Peek(0xc80b) == 0x7e &&
		mem.Peek(0xc80f) == 0 && hw.CPUPort&7 == 7
	text.CopyCharROM(0xc800, true)
	ok = ok && mem.Peek(0xc808) == 0 && mem.Peek(0xc80a) == 0x3c && mem.Peek(0xc80c) == 0x3e
	text.DefineChar(0xc800, 2, &glyph)
	check(12, ok && mem.Peek(0xc80f) == 0 && mem.Peek(0xc810) == 1 && mem.Peek(0xc817) == 8)
	frames(2)
	check(13, kernal.Jiffies() != t0) // interrupts are on again
}

func testConv() {
	// 20-24: numbers as strings
	check(20, conv.Dec(0) == "0" && conv.Dec(9) == "9" && conv.Dec(10) == "10" && conv.Dec(65535) == "65535" &&
		conv.Dec(65536) == "65536" && conv.Dec(100000) == "100000" && conv.Dec(4294967295) == "4294967295" &&
		conv.Dec(1000000000) == "1000000000" && conv.Dec(10010) == "10010")
	check(21, conv.Int(-1234) == "-1234" && conv.Int(0) == "0" && conv.Int(77) == "77" &&
		conv.Int(-2147483648) == "-2147483648" && conv.Int(-1) == "-1")
	check(22, conv.DecPad(42, 5, ' ') == "   42" && conv.DecPad(7, 3, '0') == "007" &&
		conv.DecPad(123456, 3, ' ') == "123456" && conv.DecPad(5, 0, ' ') == "5" && conv.DecPad(5, 1, '0') == "5" &&
		conv.DecPad(1, 16, '0') == "0000000000000001")
	check(23, conv.Hex8(5) == "05" && conv.Hex8(0xaf) == "AF" && conv.Hex16(0xd020) == "D020" &&
		conv.Hex16(9) == "0009" && conv.Hex32(0x12abcdef) == "12ABCDEF" && conv.Hex32(0x9000000a) == "9000000A")
	check(24, conv.Bin8(5) == "00000101" && conv.Bin8(0xff) == "11111111" &&
		conv.Bin16(0x8001) == "1000000000000001" && conv.Bin16(0) == "0000000000000000")

	// 25-26: a buffer
	b.Str("X=")
	b.Int(-300)
	b.Byte(',')
	b.Hex16(0xd020)
	b.Byte(',')
	b.Dec(100000)
	b.Byte(',')
	b.Bin8(0xa5)
	b.DecPad(9, 3, '0')
	check(25, b.String() == "X=-300,D020,100000,10100101009" && b.Len() == 30 && b.Bytes()[0] == 'X' && len(b.Bytes()) == 30)
	b.Reset()
	ok := b.Len() == 0 && b.String() == ""
	for i := 0; i < 5; i++ {
		b.Str("0123456789")
	}
	b.Byte('!')
	b.Hex8(1)
	ok = ok && b.Len() == conv.BufSize && b.String() == "0123456789012345678901234567890123456789"
	b.Reset()
	b.Hex32(0xdeadbeef)
	b.Bin16(0x00ff)
	b.Hex8(0x0f)
	check(26, ok && b.String() == "DEADBEEF00000000111111110F")

	// 27: printed at the cursor
	text.Clear()
	conv.PrintHex8(0x3c)
	conv.PrintHex16(0xbeef)
	print(" ")
	conv.PrintBin8(3)
	print(" ")
	conv.PrintDecPad(42, 4, '0')
	print(" ")
	conv.PrintHex32(0x0123fedc)
	print(" ")
	conv.PrintBin16(0x5555)
	check(27, screenIs(0x0400, "3CBEEF 00000011 0042 0123FEDC 0101010101") && screenIs(0x0428, "010101 "))
}

func testMem() {
	// 30: words
	mem.PokeWord(0xc400, 0xbeef)
	check(30, mem.Peek(0xc400) == 0xef && mem.Peek(0xc401) == 0xbe && mem.PeekWord(0xc400) == 0xbeef)

	// 31: copies of an odd and of an even number of bytes, and of one
	for i := range from {
		from[i] = 0x40 + byte(i)
	}
	ok := true
	for _, n := range sizes {
		for i := range to {
			to[i] = 0xee
		}
		copy(to[:n], from[:])
		for i := range to {
			want := byte(0xee)
			if byte(i) < n {
				want = 0x40 + byte(i)
			}
			if to[i] != want {
				ok = false
			}
		}
	}
	check(31, ok)
	// 32: more than a page, and front to back: a move down by one where
	// the ranges overlap
	mem.Fill(0xc000, 300, 0xaa)
	mem.Poke(0xc000, 1)
	mem.Copy(0xc200, 0xc000, 300)
	ok = mem.Peek(0xc200) == 1 && mem.Peek(0xc201) == 0xaa && mem.Peek(0xc200+299) == 0xaa
	mem.Fill(0xc600, 40, 0)
	for i := byte(0); i < 40; i++ {
		mem.Poke(0xc600+uintptr(i), i)
	}
	mem.Copy(0xc600, 0xc601, 39)
	check(32, ok && mem.Peek(0xc600) == 1 && mem.Peek(0xc600+38) == 39 && mem.Peek(0xc600+39) == 39)
}

func testSys() {
	// 40: a machine code call with registers
	mem.Poke(0xc500, 0x18) // clc
	mem.Poke(0xc501, 0x69) // adc #1
	mem.Poke(0xc502, 0x01)
	mem.Poke(0xc503, 0x60) // rts
	r := sys.Call(0xc500, sys.Regs{A: 41, X: 7, Y: 9})
	check(40, r.A == 42 && r.X == 7 && r.Y == 9 && !r.Carry())
	// 41: the carry flag goes in and comes back
	mem.Poke(0xc500, 0x69) // adc #0
	mem.Poke(0xc501, 0x00)
	mem.Poke(0xc502, 0x60) // rts
	r = sys.Call(0xc500, sys.Regs{A: 41, P: 1})
	ok := r.A == 42 && !r.Carry()
	r = sys.Call(0xc500, sys.Regs{A: 0xff, P: 1})
	ok = ok && r.A == 0 && r.Carry() && r.P&2 != 0
	// the KERNAL's PLOT: carry clear sets the cursor, carry set reads it
	sys.Call(0xfff0, sys.Regs{X: 5, Y: 7})
	r = sys.Call(0xfff0, sys.Regs{P: 1})
	check(41, ok && r.X == 5 && r.Y == 7)
	sys.Jsr(0xc500, 1)

	// 42: interrupts off and on again, also nested
	s1 := sys.DisableInterrupts()
	s2 := sys.DisableInterrupts()
	t0 := kernal.Jiffies()
	frames(3)
	ok = kernal.Jiffies() == t0
	sys.RestoreInterrupts(s2)
	frames(3)
	ok = ok && kernal.Jiffies() == t0
	sys.RestoreInterrupts(s1)
	frames(3)
	check(42, ok && kernal.Jiffies() != t0 && s1&4 == 0 && s2&4 != 0)
}

func testHW() {
	// 50-51: the raster beam
	ok := true
	for i := 0; i < 200; i++ {
		if hw.RasterLine() >= 312 {
			ok = false
		}
	}
	hw.WaitRaster(100)
	l := hw.RasterLine()
	ok = ok && l >= 100 && l < 120
	hw.WaitRaster(20)
	l = hw.RasterLine()
	ok = ok && l >= 20 && l < 40
	hw.WaitFrame()
	l = hw.RasterLine()
	check(50, ok && l >= 251 && l < 271)
	t0 := kernal.Jiffies()
	frames(2)
	t1 := kernal.Jiffies()
	lo, mid, _ := kernal.Rdtim()
	check(51, t1-t0 >= 1 && t1-t0 <= 3 && (uint16(mid)<<8|uint16(lo))-t1 <= 1)

	// 52: input
	check(52, input.Joy(1) == 0 && input.Joy(2) == 0 && input.Key() == 0)
}

func testSprites() {
	// 60-61: positions
	sprite.Move(5, 400, 50)
	sprite.Move(2, 300, 100)
	sprite.SetColor(2, hw.Yellow)
	sprite.SetImage(2, 13)
	check(60, sprite.X(2) == 300 && sprite.Y(2) == 100 && hw.VIC.SpriteXMSB == 0x24 && sprite.X(5) == 400 &&
		hw.VIC.SpriteColor[2]&15 == hw.Yellow && hw.SpritePointers[2] == 13)
	sprite.Move(2, 20, 101)
	check(61, sprite.X(2) == 20 && sprite.Y(2) == 101 && hw.VIC.SpriteXMSB == 0x20 && sprite.X(5) == 400 &&
		sprite.Y(5) == 50 && sprite.X(0) == 0)
	sprite.Move(5, 0, 0)

	// 62-63: the registers with one bit per sprite
	sprite.Show(4)
	sprite.Show(7)
	sprite.Expand(1, true, false)
	sprite.SetMulticolor(3, true)
	sprite.Behind(6, true)
	ok := hw.VIC.SpriteEnable == 0x90 && hw.VIC.SpriteExpandX == 2 && hw.VIC.SpriteExpandY == 0 &&
		hw.VIC.SpriteMulticolor == 8 && hw.VIC.SpritePriority == 0x40
	sprite.Hide(4)
	sprite.Expand(1, false, true)
	sprite.Expand(0, true, true)
	check(62, ok && hw.VIC.SpriteEnable == 0x80 && hw.VIC.SpriteExpandX == 1 && hw.VIC.SpriteExpandY == 3)
	sprite.HideAll()
	sprite.Expand(0, false, false)
	sprite.Expand(1, false, false)
	sprite.SetMulticolor(3, false)
	sprite.Behind(6, false)
	check(63, hw.VIC.SpriteEnable == 0 && hw.VIC.SpriteExpandX == 0 && hw.VIC.SpriteExpandY == 0 &&
		hw.VIC.SpriteMulticolor == 0 && hw.VIC.SpritePriority == 0 && sprite.Hit(4, 2) && !sprite.Hit(4, 3))
}

func testSound() {
	// 70: notes
	check(70, sound.Pitch(4, 9) == sound.A4 && sound.NoteFreq(sound.A4) == 7493 && sound.NoteFreq(200) == 65535 &&
		sound.FreqA4 == 7493 && sound.NoteFreq(sound.C3) == sound.FreqC3 && sound.NoteFreq(sound.C5) == sound.FreqC5)

	// 71-73: voice 3 can be read back: its oscillator and its envelope
	sound.Reset()
	sound.Volume(0)
	sound.ADSR(2, 0, 0, 15, 0)
	sound.Tone(2, 0x4000, sound.Sawtooth)
	a := hw.SID.Osc3
	frames(1)
	c := hw.SID.Osc3
	frames(1)
	check(71, a != c && hw.SID.Env3 > 200) // the oscillator runs, the envelope is up
	sound.Freq(2, 0)
	a = hw.SID.Osc3
	frames(1)
	ok := a == hw.SID.Osc3 // stopped
	sound.NoteOff(2)
	frames(2)
	check(72, ok && hw.SID.Env3 < 20) // released
	sound.PulseWidth(2, 0x800)
	sound.Freq(2, 0x1234)
	sound.Play(2, sound.Pulse)
	ok = true
	for i := 0; i < 50; i++ {
		v := hw.SID.Osc3
		if v != 0 && v != 0xff {
			ok = false
		}
	}
	frames(1)
	ok = ok && hw.SID.Env3 > 200
	sound.NoteOn(2, sound.A4, sound.Triangle)
	sound.NoteOn(1, sound.C4, sound.Pulse)
	sound.NoteOn(0, sound.E4, sound.Sawtooth)
	sound.NoteOff(0)
	sound.NoteOff(1)
	sound.Reset()
	frames(2)
	check(73, ok && hw.SID.Env3 < 20)
}

func testIRQ() {
	// 80: interrupt handlers that write to the screen, while the main
	// program fills and writes it too
	text.Fill(0x20, hw.White)
	irq.Add(60, mark)
	irq.Add(160, mark)
	ok := true
	round := byte(0)
	for markAt < 20 {
		code := 0x30 + round&15
		text.FillRect(4, 5, 30, 12, code, round&15)
		text.PutString(4, 20, "0123456789012345678901234567890123", round&7)
		if scr(4, 5) != code || scr(33, 16) != code || scr(20, 10) != code || col(33, 16) != round&15 ||
			scr(34, 16) != 0x20 || scr(4, 17) != 0x20 || scr(37, 20) != 0x33 || col(37, 20) != round&7 {
			ok = false
		}
		round++
	}
	irq.Stop()
	sum := byte(0)
	for _, m := range marks {
		sum += m
	}
	check(80, ok && sum >= 20 && round > 2 && scr(39, 0) == markAt && col(39, 0) == 2 && irq.Count() == 0)
}

func main() {
	testText()
	testConv()
	testMem()
	testSys()
	testHW()
	testSprites()
	testSound()
	testIRQ()

	text.Clear()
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
