//go:build !c64

package sound

import "github.com/guidobonerz/c64_go/c64/hw"

func Reset() {
	for v := byte(0); v < 3; v++ {
		hw.SID.Voice[v].Control = 0
		hw.SID.Voice[v].AD = 0
		hw.SID.Voice[v].SR = 0
		control[v] = 0
	}
	modeVol = 0
	hw.SID.ModeVolume = 0
	hw.SID.Resonance = 0
}

func Freq(voice byte, f uint16) { hw.SID.Voice[voice%3].Freq = f }

func PulseWidth(voice byte, w uint16) { hw.SID.Voice[voice%3].Pulse = w }

func ADSR(voice, attack, decay, sustain, release byte) {
	hw.SID.Voice[voice%3].AD = attack<<4 | decay&15
	hw.SID.Voice[voice%3].SR = sustain<<4 | release&15
}

func Play(voice, wave byte) {
	control[voice%3] = wave | Gate
	hw.SID.Voice[voice%3].Control = control[voice%3]
}

func Tone(voice byte, freq uint16, wave byte) {
	Freq(voice, freq)
	Play(voice, wave)
}

func NoteOff(voice byte) {
	control[voice%3] &^= Gate
	hw.SID.Voice[voice%3].Control = control[voice%3]
}
