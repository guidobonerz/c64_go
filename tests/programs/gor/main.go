// Goroutines: go f(args) runs f as a task that the timer interrupt switches.
package main

import (
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/irq"
	"github.com/guidobonerz/c64_go/c64/sys"
)

var counts [2]uint16
var done [2]bool
var sum uint16

// Frames are static: a function runs in one goroutine at a time, so the
// two counters are two functions.
func countA(n uint16) {
	for i := uint16(0); i < n; i++ {
		counts[0]++
	}
	done[0] = true
}

func countB(n uint16, step byte) {
	for i := uint16(0); i < n; i++ {
		counts[1] += uint16(step)
	}
	done[1] = true
}

func add(a, b, c byte) {
	sys.Sei()
	sum += uint16(a) + uint16(b) + uint16(c)
	sys.Cli()
}

var ticks byte

func forever() {
	for {
		ticks++
	}
}

var frames byte
var isLate bool

func frame() { frames++ }
func late()  { isLate = true }

func main() {
	ok := true
	go countA(3000)
	go countB(2000, 2)
	// main works too, and waits for both
	var m uint16
	for !done[0] || !done[1] {
		m++
	}
	if counts[0] != 3000 || counts[1] != 4000 || m == 0 {
		ok = false
	}
	// the tasks are free again
	go add(1, 2, 3)
	for sum != 6 {
	}
	go add(10, 20, 30)
	go forever()
	for sum != 66 {
	}
	t := ticks
	for ticks == t {
	}
	// raster interrupts and goroutines together: the handler runs every
	// frame, the goroutine and main go on
	irq.OnFrame(frame)
	t = ticks
	for frames < 5 {
	}
	if ticks == t {
		ok = false
	}
	// started while the raster interrupt is installed
	go late()
	for !isLate {
	}
	irq.Stop()
	t = ticks
	for ticks == t {
	}
	if ok {
		hw.VIC.Border = hw.Green
	} else {
		hw.VIC.Border = hw.Red
	}
	for {
	}
}
