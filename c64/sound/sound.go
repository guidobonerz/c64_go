// Package sound plays notes and effects on the SID and SID tunes (PSID
// files) in a raster interrupt.
//
//	sound.Volume(15)
//	sound.ADSR(0, 0, 9, 0, 0)
//	sound.NoteOn(0, sound.C4, sound.Pulse)
//
// The SID registers are write-only, so the package keeps copies of the
// control and volume registers.
package sound

import "github.com/guidobonerz/c64_go/c64/hw"

// Waveforms and control bits.
const (
	Gate     = 0x01
	Sync     = 0x02
	Ring     = 0x04
	Test     = 0x08
	Triangle = 0x10
	Sawtooth = 0x20
	Pulse    = 0x40
	Noise    = 0x80
)

// Filter modes (for Filter) and routing bits.
const (
	LowPass   = 0x10
	BandPass  = 0x20
	HighPass  = 0x40
	Voice3Off = 0x80

	FilterVoice1 = 1
	FilterVoice2 = 2
	FilterVoice3 = 4
)

// Notes: octave*12 + semitone, C0 = 0 ... B7 = 95.
const (
	C0 = iota
	Cs0
	D0
	Ds0
	E0
	F0
	Fs0
	G0
	Gs0
	A0
	As0
	B0
)

// Common notes of octaves 3 to 5.
const (
	C3 = 36 + iota
	Cs3
	D3
	Ds3
	E3
	F3
	Fs3
	G3
	Gs3
	A3
	As3
	B3
	C4
	Cs4
	D4
	Ds4
	E4
	F4
	Fs4
	G4
	Gs4
	A4
	As4
	B4
	C5
)

// Frequencies (PAL register values) of the notes C0..B7.
var noteFreq = [96]uint16{
	278, 295, 313, 331, 351, 372, 394, 417, 442, 468, 496, 526,
	557, 590, 625, 662, 702, 743, 788, 834, 884, 937, 992, 1051,
	1114, 1180, 1250, 1325, 1403, 1487, 1575, 1669, 1768, 1873, 1985, 2103,
	2228, 2360, 2500, 2649, 2807, 2973, 3150, 3338, 3536, 3746, 3969, 4205,
	4455, 4720, 5001, 5298, 5613, 5947, 6300, 6675, 7072, 7493, 7938, 8410,
	8910, 9440, 10001, 10596, 11226, 11894, 12601, 13350, 14144, 14985, 15876, 16820,
	17820, 18880, 20003, 21192, 22452, 23787, 25202, 26700, 28288, 29970, 31752, 33640,
	35641, 37760, 40005, 42384, 44904, 47574, 50403, 53401, 56576, 59940, 63504, 65535,
}

var (
	control [3]byte
	modeVol byte
)

// NoteFreq returns the SID frequency of a note (0-95).
func NoteFreq(note byte) uint16 {
	if note > 95 {
		note = 95
	}
	return noteFreq[note]
}

// Reset silences the SID.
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

// Volume sets the main volume (0-15).
func Volume(v byte) {
	modeVol = modeVol&0xf0 | v&15
	hw.SID.ModeVolume = modeVol
}

// Freq sets the frequency register of a voice (0-2).
func Freq(voice byte, f uint16) { hw.SID.Voice[voice].Freq = f }

// PulseWidth sets the pulse width (0-4095) of a voice.
func PulseWidth(voice byte, w uint16) { hw.SID.Voice[voice].Pulse = w }

// ADSR sets the envelope of a voice (each 0-15).
func ADSR(voice, attack, decay, sustain, release byte) {
	hw.SID.Voice[voice].AD = attack<<4 | decay&15
	hw.SID.Voice[voice].SR = sustain<<4 | release&15
}

// Play starts a voice with the waveform at its current frequency.
func Play(voice, wave byte) {
	control[voice] = wave | Gate
	hw.SID.Voice[voice].Control = control[voice]
}

// NoteOn plays a note (0-95) with a waveform.
func NoteOn(voice, note, wave byte) {
	hw.SID.Voice[voice].Freq = NoteFreq(note)
	Play(voice, wave)
}

// NoteOff starts the release of a voice.
func NoteOff(voice byte) {
	control[voice] &^= Gate
	hw.SID.Voice[voice].Control = control[voice]
}

// Filter sets cutoff (0-2047), resonance (0-15), the voices to filter
// (FilterVoice1|...) and the mode (LowPass, BandPass, HighPass).
func Filter(cutoff uint16, resonance, voices, mode byte) {
	hw.SID.Cutoff = cutoff&7 | (cutoff>>3)<<8
	hw.SID.Resonance = resonance<<4 | voices&15
	modeVol = modeVol&15 | mode&0xf0
	hw.SID.ModeVolume = modeVol
}
