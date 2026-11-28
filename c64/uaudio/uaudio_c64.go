//go:build c64

package uaudio

// Present reports whether the sampler is mapped: its version register
// reads $10.
func Present() bool

// Finished returns the voices whose sample has ended (bit n: voice n),
// if they were started with the flag IRQ.
func Finished() byte

// set1 writes one register of a voice.
func set1(voice, reg, value byte)

// set writes the lowest bytes bytes of value into the registers of a
// voice from reg on, high byte first.
func set(voice, reg byte, value uint32, bytes byte)
