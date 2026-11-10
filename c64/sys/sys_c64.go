//go:build c64

package sys

// Exit returns to BASIC from anywhere, restoring the zero page, the IRQ
// vector and the VIC/SID state saved at start.
func Exit()

// Sei disables interrupts.
func Sei()

// Cli enables interrupts.
func Cli()

// Jsr calls the machine code routine at addr with A = a.
func Jsr(addr uint16, a byte)
