// Package sound plays notes and effects on the SID and SID tunes (PSID
// files) in a raster interrupt.
//
//	sound.Volume(15)
//	sound.ADSR(0, 0, 9, 0, 0)
//	sound.NoteOn(0, sound.C4, sound.Pulse)
//
// The SID registers are write-only, so the package keeps copies of the
// control and volume registers. Voices are numbered 0-2. The routines
// that write the registers of a voice are assembly (sound.rat).
//
// NoteOn looks the frequency of a note up in a table of all 96 notes
// (192 bytes). A program that knows its notes when it is written can use
// Tone with the constants FreqC3...FreqC5 and does without the table.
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

// Frequencies (PAL register values) of the notes C3...C5, for Tone.
const (
	FreqC3  = 2228
	FreqCs3 = 2360
	FreqD3  = 2500
	FreqDs3 = 2649
	FreqE3  = 2807
	FreqF3  = 2973
	FreqFs3 = 3150
	FreqG3  = 3338
	FreqGs3 = 3536
	FreqA3  = 3746
	FreqAs3 = 3969
	FreqB3  = 4205
	FreqC4  = 4455
	FreqCs4 = 4720
	FreqD4  = 5001
	FreqDs4 = 5298
	FreqE4  = 5613
	FreqF4  = 5947
	FreqFs4 = 6300
	FreqG4  = 6675
	FreqGs4 = 7072
	FreqA4  = 7493
	FreqAs4 = 7938
	FreqB4  = 8410
	FreqC5  = 8910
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
	control [3]byte // copies of the control registers (also used by sound.rat)
	modeVol byte    // copy of $D418
)

// Pitch returns the note semitone (0 = C ... 11 = B) of octave (0-7).
func Pitch(octave, semitone byte) byte { return octave*12 + semitone }

// NoteFreq returns the SID frequency of a note (0-95).
func NoteFreq(note byte) uint16 {
	if note > 95 {
		note = 95
	}
	return noteFreq[note]
}

// Volume sets the main volume (0-15).
func Volume(v byte) {
	modeVol = modeVol&0xf0 | v&15
	hw.SID.ModeVolume = modeVol
}

// NoteOn plays a note (0-95) with a waveform.
func NoteOn(voice, note, wave byte) { Tone(voice, NoteFreq(note), wave) }

// Filter sets cutoff (0-2047), resonance (0-15), the voices to filter
// (FilterVoice1|...) and the mode (LowPass, BandPass, HighPass).
func Filter(cutoff uint16, resonance, voices, mode byte) {
	hw.SID.Cutoff = cutoff&7 | (cutoff>>3)<<8
	hw.SID.Resonance = resonance<<4 | voices&15
	modeVol = modeVol&15 | mode&0xf0
	hw.SID.ModeVolume = modeVol
}
