// Library test: border green when all checks pass.
package main

import (
	"github.com/guidobonerz/c64_go/c64/gfx"
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/irq"
	"github.com/guidobonerz/c64_go/c64/kernal"
	"github.com/guidobonerz/c64_go/c64/mem"
	"github.com/guidobonerz/c64_go/c64/sound"
	"github.com/guidobonerz/c64_go/c64/sprite"
	"github.com/guidobonerz/c64_go/c64/text"
)

var failed bool

func check(n byte, ok bool) {
	if !ok {
		print("FAIL ", n, "\n")
		failed = true
	}
}

var ticks byte
var top, bottom byte

func tick()     { ticks++ }
func onTop()    { top++ }
func onBottom() { bottom++ }

var shape = [63]byte{0xff, 0xff, 0xff, 0x81, 0x81, 0x81}

func main() {
	// text
	check(1, text.ScreenCode('A') == 1 && text.ScreenCode('1') == '1' && text.ScreenCode(0xc1) == 0x41)
	text.PutString(5, 20, "GO64", hw.Yellow)
	check(2, hw.Screen[805] == 7 && hw.Screen[806] == 15 && hw.ColorRAM[806]&15 == hw.Yellow)
	check(3, text.Offset(39, 24) == 999)

	// mem
	mem.Fill(0xc000, 400, 0)
	mem.Fill(0xc000, 300, 0xaa)
	check(10, mem.Peek(0xc000) == 0xaa && mem.Peek(0xc12b) == 0xaa && mem.Peek(0xc12c) == 0)
	mem.Poke(0xc200, 7)
	mem.Copy(0xc201, 0xc200, 1)
	check(11, mem.Peek(0xc201) == 7)
	b := mem.Bytes(0xc000, 4)
	b[3] = 9
	check(12, mem.Peek(0xc003) == 9 && len(b) == 4)

	// sprites
	sprite.Load(13, shape[:])
	sprite.SetImage(3, 13)
	sprite.Move(3, 300, 100)
	sprite.SetColor(3, hw.Cyan)
	sprite.Show(3)
	check(20, sprite.X(3) == 300 && sprite.Y(3) == 100 && hw.VIC.SpriteEnable&8 != 0)
	check(21, mem.Peek(13*64+3) == 0x81 && hw.SpritePointers[3] == 13)
	sprite.Move(3, 100, 120)
	check(22, sprite.X(3) == 100 && hw.VIC.SpriteXMSB&8 == 0)
	sprite.Hide(3)
	check(23, hw.VIC.SpriteEnable&8 == 0)

	// sound
	check(30, sound.NoteFreq(sound.A4) == 7493 && sound.NoteFreq(200) == 65535)
	sound.Volume(15)
	sound.ADSR(0, 0, 0, 15, 0)
	sound.NoteOn(0, sound.C4, sound.Triangle)
	sound.NoteOff(0)
	sound.Reset()

	// kernal
	kernal.Plot(10, 3)
	row, col := kernal.Cursor()
	check(40, row == 10 && col == 3)
	t0 := kernal.Jiffies()

	// raster interrupts
	irq.Add(60, onTop)
	irq.Add(200, onBottom)
	for i := 0; i < 10; i++ {
		hw.WaitFrame()
	}
	irq.Stop()
	check(50, top >= 8 && bottom >= 8 && top <= 11 && bottom <= 11)
	check(51, kernal.Jiffies() != t0) // the clock keeps running in our IRQ
	irq.OnFrame(tick)
	for i := 0; i < 5; i++ {
		hw.WaitFrame()
	}
	irq.Stop()
	check(52, ticks >= 3)

	// bitmap graphics
	gfx.Hires(hw.White, hw.Black)
	gfx.Plot(10, 10)
	gfx.Line(0, 0, 319, 199)
	gfx.Circle(160, 100, 40)
	ok := gfx.Point(10, 10) && gfx.Point(0, 0) && gfx.Point(319, 199) && gfx.Point(200, 100) && !gfx.Point(11, 10)
	gfx.Pen = 0
	gfx.Plot(10, 10)
	ok = ok && !gfx.Point(10, 10)
	gfx.Text()
	check(60, ok)

	kernal.Plot(12, 0)
	if failed {
		hw.VIC.Border = hw.Red
	} else {
		println("ALL OK")
		hw.VIC.Border = hw.Green
	}
	for {
	}
}
