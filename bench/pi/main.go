// The example pi with the computation measured by the CIA 2 timers: prints
// the cycles and the sum of the groups of digits (bench/run.ps1).
package main

import (
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/kernal"
)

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


// CIA 2: timer A counts cycles, timer B its underflows.
func start() {
	hw.CIA2.CRA = 0
	hw.CIA2.CRB = 0
	hw.CIA2.TimerA = 0xffff
	hw.CIA2.TimerB = 0xffff
	hw.CIA2.CRB = 0x51
	hw.CIA2.CRA = 0x11
}

func stop() uint32 {
	hw.CIA2.CRA = 0
	a, b := hw.CIA2.TimerA, hw.CIA2.TimerB
	return uint32(^b)<<16 | uint32(^a)
}

func main() {
	start()
	compute()
	time := stop()
	kernal.Chrout(kernal.Clear)
	for _, group := range out {
		print4(group)
	}
	kernal.Chrout(kernal.Return)
	sum := uint32(0)
	for _, group := range out {
		sum += uint32(group)
	}
	println("TIME", time)
	println("SUM", sum)
}
