// Package irq runs Go functions in raster interrupts.
//
//	irq.Add(50, top)      // at raster line 50
//	irq.Add(200, bottom)  // at line 200
//
// Handlers run in the order they were added and must be added with
// ascending lines. After the last handler of each frame the KERNAL's
// keyboard scan and jiffy clock run. A handler costs about 6 raster lines
// of overhead; if it runs past the next handler's line, that handler
// follows immediately. The CIA timer interrupt is switched off
// while handlers are installed.
//
// The handlers are func() values. The dispatcher saves the runtime's zero
// page registers, so handlers can use any Go code, with one rule: frames
// are static, so a Go function must not be running in the main program
// and in an interrupt handler at the same time.
package irq

// MaxHandlers is the number of raster handlers.
const MaxHandlers = 8

var (
	lines    [MaxHandlers]byte
	handlers [MaxHandlers]func()
	count    byte
	cur      byte
	this     byte // handler being run (used by irq.rat)
)

// Add installs f at raster line (0-255).
func Add(line byte, f func()) {
	if count == MaxHandlers {
		return
	}
	lines[count] = line
	handlers[count] = f
	count++
	install()
}

// OnFrame runs f once per frame at the bottom of the screen.
func OnFrame(f func()) { Add(251, f) }

// Stop removes all handlers and restores the KERNAL interrupt.
func Stop() {
	uninstall()
	count = 0
	cur = 0
}

// Count returns the number of installed handlers.
func Count() byte { return count }
