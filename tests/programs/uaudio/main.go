// End-to-end test of c64/uaudio. mimic has no Ultimate Audio, so this
// only checks what can be checked without it: the sampler is reported as
// absent, the rate values are right, and the calls come back.
// Border green = all passed.
package main

import (
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/uaudio"
)

const r22 = uaudio.Clock/22050 - 2

// Variables, so that the compiler cannot work it out.
var (
	hz    uint32 = 11025
	voice byte   = 2
)

func main() {
	hw.VIC.Border = hw.Blue // running
	ok := !uaudio.Present()
	ok = ok && r22 == 281 && uaudio.Rate(hz) == 564 && uaudio.Rate(8000) == 779
	ok = ok && uaudio.ClockU64/44100-3 == 148
	// Nothing is mapped at $DF20: the writes go nowhere.
	v := uaudio.Voice(voice)
	v.Sample(0x012345, 8000)
	v.Rate(r22)
	v.Volume(40)
	v.Pan(uaudio.Center)
	v.Repeat(0, 4000)
	v.Play(uaudio.Repeat)
	v.Stop()
	v.ClearFinished()
	uaudio.Finished()
	uaudio.StopAll()
	if ok {
		hw.VIC.Border = hw.Green
	} else {
		hw.VIC.Border = hw.Red
	}
	for {
	}
}
