// Music: plays a melody on voice 1 with a bass on voice 2, timed with the
// jiffy clock.
package main

import (
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/kernal"
	"github.com/guidobonerz/c64_go/c64/sound"
	"github.com/guidobonerz/c64_go/c64/text"
)

type note struct {
	pitch, length byte // length in jiffies; pitch 0 = rest
}

var melody = [...]note{
	{sound.E4, 15}, {sound.D4, 15}, {sound.C4, 15}, {sound.D4, 15},
	{sound.E4, 15}, {sound.E4, 15}, {sound.E4, 30},
	{sound.D4, 15}, {sound.D4, 15}, {sound.D4, 30},
	{sound.E4, 15}, {sound.G4, 15}, {sound.G4, 30},
	{sound.E4, 15}, {sound.D4, 15}, {sound.C4, 15}, {sound.D4, 15},
	{sound.E4, 15}, {sound.E4, 15}, {sound.E4, 15}, {sound.E4, 15},
	{sound.D4, 15}, {sound.D4, 15}, {sound.E4, 15}, {sound.D4, 15},
	{sound.C4, 60},
}

var bass = [4]byte{sound.C3, sound.G3, sound.A3, sound.F3}

func wait(jiffies byte) {
	start := kernal.Jiffies()
	for kernal.Jiffies()-start < uint16(jiffies) {
	}
}

func main() {
	text.Colors(hw.Blue, hw.Black)
	text.Clear()
	text.Println("GO64 MUSIC")
	sound.Reset()
	sound.Volume(15)
	sound.ADSR(0, 0, 9, 4, 4)
	sound.PulseWidth(0, 0x800)
	sound.ADSR(1, 0, 4, 10, 6)
	for i, n := range melody {
		if i%4 == 0 {
			sound.NoteOn(1, bass[(i/4)%4], sound.Triangle)
		}
		if n.pitch != 0 {
			sound.NoteOn(0, n.pitch, sound.Pulse)
		}
		hw.VIC.Border = n.pitch & 15
		wait(n.length - 3)
		sound.NoteOff(0)
		wait(3)
	}
	sound.NoteOff(1)
	wait(60)
	sound.Reset()
	text.Println("DONE")
}
