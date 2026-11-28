// Package conv turns numbers into text: decimal (also padded to a
// width), hexadecimal and binary. The builtin print and println already
// write plain decimal numbers; this package has what they lack.
//
//	print("ADDR $", conv.Hex16(0xd020), " SCORE ", conv.DecPad(score, 6, '0'))
//	text.PutString(30, 0, conv.Dec(lives), hw.White)
//
// The functions that return a string return a view of one buffer of the
// package: use (print, copy) the text before the next call of a function
// of this package. A Buf collects several pieces in a text of its own.
//
// The digits are made in assembly (conv.rat), without division: powers
// of ten are subtracted.
package conv

// scratch holds the result of the conversion routines (conv.rat): the
// text starts at offset at, the bytes before it are for padding and the
// sign.
var scratch [32]byte

const at = 16

// Dec returns n in decimal (1 to 10 digits).
func Dec(n uint32) string {
	k := dec(n)
	return string(scratch[at : at+k])
}

// Int returns n in decimal, with a minus sign if it is negative.
func Int(n int32) string {
	if n >= 0 {
		return Dec(uint32(n))
	}
	k := dec(uint32(-n))
	scratch[at-1] = '-'
	return string(scratch[at-1 : at+k])
}

// DecPad returns n in decimal, filled up on the left with pad (' ' or
// '0') to width characters (up to 16). A number with more digits than
// width is not cut off.
func DecPad(n uint32, width, pad byte) string {
	k := dec(n)
	i := byte(at)
	for k < width && i != 0 {
		i--
		scratch[i] = pad
		k++
	}
	return string(scratch[i : i+k])
}

// Hex8 returns v as two hex digits.
func Hex8(v byte) string {
	hex(uint16(v), at)
	return string(scratch[at+2 : at+4])
}

// Hex16 returns v as four hex digits.
func Hex16(v uint16) string {
	hex(v, at)
	return string(scratch[at : at+4])
}

// Hex32 returns v as eight hex digits.
func Hex32(v uint32) string {
	hex(uint16(v>>16), at)
	hex(uint16(v), at+4)
	return string(scratch[at : at+8])
}

// Bin8 returns v as eight binary digits.
func Bin8(v byte) string {
	bin(uint16(v))
	return string(scratch[at+8 : at+16])
}

// Bin16 returns v as sixteen binary digits.
func Bin16(v uint16) string {
	bin(v)
	return string(scratch[at : at+16])
}

// PrintDecPad prints n in decimal at the cursor, filled up on the left
// with pad to width characters (see DecPad).
func PrintDecPad(n uint32, width, pad byte) { print(DecPad(n, width, pad)) }

// PrintHex8 prints v as two hex digits at the cursor.
func PrintHex8(v byte) { print(Hex8(v)) }

// PrintHex16 prints v as four hex digits at the cursor.
func PrintHex16(v uint16) { print(Hex16(v)) }

// PrintHex32 prints v as eight hex digits at the cursor.
func PrintHex32(v uint32) { print(Hex32(v)) }

// PrintBin8 prints v as eight binary digits at the cursor.
func PrintBin8(v byte) { print(Bin8(v)) }

// PrintBin16 prints v as sixteen binary digits at the cursor.
func PrintBin16(v uint16) { print(Bin16(v)) }

// BufSize is the capacity of a Buf.
const BufSize = 40

// Buf is a fixed-size text buffer: text and numbers are added at its
// end; what does not fit is dropped. The zero value is an empty buffer.
//
//	var b conv.Buf
//	b.Str("X=")
//	b.Int(x)
//	text.PutString(0, 24, b.String(), hw.White)
type Buf struct {
	n    byte
	data [BufSize]byte
}

// Reset empties the buffer.
func (b *Buf) Reset() { b.n = 0 }

// Len returns the number of bytes in the buffer.
func (b *Buf) Len() byte { return b.n }

// Bytes returns the text (the memory of the buffer, not a copy).
func (b *Buf) Bytes() []byte { return b.data[:b.n] }

// String returns the text (the memory of the buffer, not a copy).
func (b *Buf) String() string { return string(b.data[:b.n]) }

// Byte adds one character.
func (b *Buf) Byte(c byte) {
	if b.n < BufSize {
		b.data[b.n] = c
		b.n++
	}
}

// Str adds a string.
func (b *Buf) Str(s string) {
	for i := 0; i < len(s); i++ {
		if b.n == BufSize {
			return
		}
		b.data[b.n] = s[i]
		b.n++
	}
}

// Dec adds n in decimal.
func (b *Buf) Dec(n uint32) { b.Str(Dec(n)) }

// Int adds n in decimal, with a minus sign if it is negative.
func (b *Buf) Int(n int32) { b.Str(Int(n)) }

// DecPad adds n in decimal, padded to width (see DecPad).
func (b *Buf) DecPad(n uint32, width, pad byte) { b.Str(DecPad(n, width, pad)) }

// Hex8 adds v as two hex digits.
func (b *Buf) Hex8(v byte) { b.Str(Hex8(v)) }

// Hex16 adds v as four hex digits.
func (b *Buf) Hex16(v uint16) { b.Str(Hex16(v)) }

// Hex32 adds v as eight hex digits.
func (b *Buf) Hex32(v uint32) { b.Str(Hex32(v)) }

// Bin8 adds v as eight binary digits.
func (b *Buf) Bin8(v byte) { b.Str(Bin8(v)) }

// Bin16 adds v as sixteen binary digits.
func (b *Buf) Bin16(v uint16) { b.Str(Bin16(v)) }
