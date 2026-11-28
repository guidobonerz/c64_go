//go:build c64

package sound

// Reset silences the SID.
func Reset()

// Freq sets the frequency register of a voice (0-2).
func Freq(voice byte, f uint16)

// PulseWidth sets the pulse width (0-4095) of a voice.
func PulseWidth(voice byte, w uint16)

// ADSR sets the envelope of a voice (each 0-15).
func ADSR(voice, attack, decay, sustain, release byte)

// Play starts a voice with the waveform at its current frequency.
func Play(voice, wave byte)

// Tone plays a frequency with a waveform: NoteOn for a frequency that is
// known already (FreqC4, or NoteFreq(n) stored in a table of a tune).
func Tone(voice byte, freq uint16, wave byte)

// NoteOff starts the release of a voice.
func NoteOff(voice byte)
