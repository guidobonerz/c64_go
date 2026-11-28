// Pi: the first 100 digits, with the spigot algorithm of Rabinowitz and
// Wagon in its well-known short form. It works on an array of 16-bit
// numbers with 32-bit multiplications and divisions and gives four digits
// per pass.
package main

import "github.com/guidobonerz/c64_go/c64/kernal"

const (
	digits = 100
	// Four digits per pass.
	groups = digits / 4
	// 14 numbers per group.
	length = groups * 14
)

var f [length + 1]uint16
var out [groups]uint16

// compute computes the digits, four per element of out.
func compute() {
	for i := 0; i < length; i++ {
		f[i] = 2000
	}
	f[length] = 0
	e := uint16(0)
	c := uint16(length)
	for k := 0; k < groups; k++ {
		d := uint32(0)
		g := uint32(c) * 2
		b := c
		for {
			d += uint32(f[b]) * 10000
			g--
			f[b] = uint16(d % g)
			d /= g
			g--
			b--
			if b == 0 {
				break
			}
			d *= uint32(b)
		}
		out[k] = e + uint16(d/10000)
		e = uint16(d % 10000)
		c -= 14
	}
}

var units = [4]uint16{1000, 100, 10, 1}

// print4 prints v with four digits.
func print4(v uint16) {
	for _, unit := range units {
		digit := byte('0')
		for v >= unit {
			v -= unit
			digit++
		}
		kernal.Chrout(digit)
	}
}

func main() {
	compute()
	kernal.Chrout(kernal.Clear)
	for _, group := range out {
		print4(group)
	}
	kernal.Chrout(kernal.Return)
}
