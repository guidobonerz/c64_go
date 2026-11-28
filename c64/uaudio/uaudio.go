// Package uaudio plays samples with Ultimate Audio, the sampler of the
// 1541 Ultimate-II+ and the Ultimate 64. Seven voices play 8 or 16 bit
// samples from the memory of the REU, each with its own rate, volume and
// stereo position.
//
// On the Ultimate, the REU must be enabled and "Map Ultimate Audio
// $DF20-DFFF" switched on (C64 and cartridge settings); the outputs of
// the sampler are routed in the audio mixer. Check with Present.
//
//	if uaudio.Present() {
//		// 8000 bytes of 8-bit sample data at the start of the REU
//		v := uaudio.Voice(0)
//		v.Sample(0, 8000)
//		v.Rate(uaudio.Clock/11025 - 2)
//		v.Volume(40)
//		v.Pan(uaudio.Center)
//		v.Play(0)
//	}
//
// The sample data has to be in the REU: load it there with the Ultimate
// (command "load REU" of the command interface, see c64/uci), or copy it
// with the registers of the REU. Samples are signed; 16-bit samples have
// the low byte first.
//
// The registers cannot be read back, and mimic does not emulate the
// sampler: this package follows the FPGA source of the Ultimate and has
// not run against hardware.
package uaudio

// Voices is the number of voices a C64 program can reach.
const Voices = 7

// Flags of Voice.Play.
const (
	Repeat      = 0x02 // start again at the loop start when the loop end is reached (Voice.Repeat)
	IRQ         = 0x04 // raise an interrupt when the sample ends (Finished)
	Bits16      = 0x10 // 16-bit samples (the default is 8 bits)
	Interleaved = 0x40 // the data is one channel of interleaved stereo, every other sample is skipped
)

// Stereo positions of Voice.Pan.
const (
	Left   = 0
	Center = 8
	Right  = 15
)

// The clock the rate counts: the rate value for a sample rate in Hz is
// Clock/hz - 2 for 8-bit samples (subtract one more for 16-bit samples),
// a constant when hz is one: uaudio.Clock/22050 - 2.
const (
	Clock    = 6250000 // 1541 Ultimate-II(+)
	ClockU64 = 6666667 // Ultimate 64
)

const enable = 0x01

// The registers of a voice.
const (
	regControl  = 0x00
	regVolume   = 0x01
	regPan      = 0x02
	regStart    = 0x04
	regLength   = 0x09
	regRate     = 0x0e
	regRepeatA  = 0x11
	regRepeatB  = 0x15
	regClearIRQ = 0x1f
)

// reuBase is where the memory of the REU is for the sampler: the top
// byte of a start address.
const reuBase = 0x01000000

// Rate returns the rate value for a sample rate in Hz, for 8-bit samples
// on a 1541 Ultimate-II(+). It divides 32-bit numbers: for a rate that
// is known when the program is compiled, write Clock/hz - 2.
func Rate(hz uint32) uint16 { return uint16(Clock/hz - 2) }

// ClearFinished clears the "finished" bits (and the interrupt) of all
// voices.
func ClearFinished() { set1(0, regClearIRQ, 0xff) }

// StopAll stops all voices.
func StopAll() {
	for v := byte(0); v < Voices; v++ {
		set1(v, regControl, 0)
	}
	ClearFinished()
}

// Voice is one of the voices 0-6.
type Voice byte

// Sample selects the sample: start is its address in the REU, length its
// length in bytes (up to 16 MB).
func (v Voice) Sample(start, length uint32) {
	set(byte(v), regStart, reuBase|start&0x00ffffff, 4)
	set(byte(v), regLength, length, 3)
}

// Rate sets the playback speed: Clock/hz - 2, or a value from Rate.
func (v Voice) Rate(value uint16) { set(byte(v), regRate, uint32(value), 2) }

// Volume sets the volume (0-63).
func (v Voice) Volume(vol byte) { set1(byte(v), regVolume, vol&63) }

// Pan sets the stereo position (0 = Left ... 15 = Right).
func (v Voice) Pan(p byte) { set1(byte(v), regPan, p&15) }

// Repeat sets the loop for the flag Repeat: when playback reaches end it
// goes on at start (both are offsets from the start of the sample).
func (v Voice) Repeat(start, end uint32) {
	set(byte(v), regRepeatA, start, 3)
	set(byte(v), regRepeatB, end, 3)
}

// Play starts the sample from its beginning, with Repeat, IRQ, Bits16,
// Interleaved or 0.
func (v Voice) Play(flags byte) {
	set1(byte(v), regControl, 0)
	set1(byte(v), regControl, flags|enable)
}

// Stop stops the voice.
func (v Voice) Stop() { set1(byte(v), regControl, 0) }

// ClearFinished clears the "finished" bit of this voice.
func (v Voice) ClearFinished() { set1(byte(v), regClearIRQ, 1) }
