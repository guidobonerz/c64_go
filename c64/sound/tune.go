package sound

import (
	"github.com/guidobonerz/c64_go/c64/irq"
	"github.com/guidobonerz/c64_go/c64/sys"
)

// Tune is a PSID tune placed at its load address by the compiler:
//
//	//c64:sid music.sid
//	var music sound.Tune
//
// The compiler fills in the fields from the file's header.
type Tune struct {
	Init      uint16
	Play      uint16
	Songs     byte
	StartSong byte
}

var playing *Tune

func tick() { sys.Jsr(playing.Play, 0) }

// Start initializes song (0 = first) and calls the player every frame from
// a raster interrupt (see package irq).
func (t *Tune) Start(song byte) {
	sys.Jsr(t.Init, song)
	playing = t
	irq.OnFrame(tick)
}

// Stop removes all raster interrupts and silences the SID.
func (t *Tune) Stop() {
	irq.Stop()
	playing = nil
	Reset()
}
