//go:build c64

package conv

// dec writes n in decimal to scratch[at:] and returns the number of
// digits.
func dec(n uint32) byte

// hex writes v as four hex digits to scratch[off:].
func hex(v uint16, off byte)

// bin writes v as sixteen binary digits to scratch[at:].
func bin(v uint16)
