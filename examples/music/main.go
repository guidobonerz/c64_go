// Music: plays a melody on voice 1 with a bass on voice 2, timed with the
// jiffy clock.
package main

import (
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/kernal"
	"github.com/guidobonerz/c64_go/c64/sound"
	"github.com/guidobonerz/c64_go/c64/text"
)

// tone is a note: its number (for the border colour), the frequency value
// of the SID and the length in jiffies. The frequencies are constants, so
// the program carries no table of all notes.
type tone struct {
	note   byte
	freq   uint16
	length byte
}

var melody = [...]tone{
	{sound.E4, sound.FreqE4, 15}, {sound.D4, sound.FreqD4, 15}, {sound.C4, sound.FreqC4, 15}, {sound.D4, sound.FreqD4, 15},
	{sound.E4, sound.FreqE4, 15}, {sound.E4, sound.FreqE4, 15}, {sound.E4, sound.FreqE4, 30},
	{sound.D4, sound.FreqD4, 15}, {sound.D4, sound.FreqD4, 15}, {sound.D4, sound.FreqD4, 30},
	{sound.E4, sound.FreqE4, 15}, {sound.G4, sound.FreqG4, 15}, {sound.G4, sound.FreqG4, 30},
	{sound.E4, sound.FreqE4, 15}, {sound.D4, sound.FreqD4, 15}, {sound.C4, sound.FreqC4, 15}, {sound.D4, sound.FreqD4, 15},
	{sound.E4, sound.FreqE4, 15}, {sound.E4, sound.FreqE4, 15}, {sound.E4, sound.FreqE4, 15}, {sound.E4, sound.FreqE4, 15},
	{sound.D4, sound.FreqD4, 15}, {sound.D4, sound.FreqD4, 15}, {sound.E4, sound.FreqE4, 15}, {sound.D4, sound.FreqD4, 15},
	{sound.C4, sound.FreqC4, 60},
}

var bass = [4]uint16{sound.FreqC3, sound.FreqG3, sound.FreqA3, sound.FreqF3}

func wait(jiffies byte) {
	start := kernal.Jiffies()
	for kernal.Jiffies()-start < uint16(jiffies) {
	}
}

func main() {
	text.Colors(hw.Blue, hw.Black)
	text.Clear()
	println("GO64 MUSIC")
	sound.Reset()
	sound.Volume(15)
	sound.ADSR(0, 0, 9, 4, 4)
	sound.PulseWidth(0, 0x800)
	sound.ADSR(1, 0, 4, 10, 6)
	for i := byte(0); i < byte(len(melody)); i++ {
		if i&3 == 0 {
			sound.Tone(1, bass[(i>>2)&3], sound.Triangle)
		}
		sound.Tone(0, melody[i].freq, sound.Pulse)
		hw.VIC.Border = melody[i].note & 15
		wait(melody[i].length - 3)
		sound.NoteOff(0)
		wait(3)
	}
	sound.NoteOff(1)
	wait(60)
	sound.Reset()
	println("DONE")
}
