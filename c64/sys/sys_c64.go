//go:build c64

package sys

// Exit returns to BASIC from anywhere, restoring the zero page, the IRQ
// vector and the VIC/SID state saved at start.
func Exit()

// Panic stops the program like a failed check: red border, "PANIC:", back
// to BASIC.
func Panic()

// Sei disables interrupts.
func Sei()

// Cli enables interrupts.
func Cli()

// DisableInterrupts disables interrupts and returns the state they were
// in, for RestoreInterrupts.
func DisableInterrupts() (state byte)

// RestoreInterrupts enables interrupts again if they were enabled when
// DisableInterrupts returned state.
func RestoreInterrupts(state byte)

// Jsr calls the machine code routine at addr with A = a.
func Jsr(addr uint16, a byte)

// Call calls the machine code routine at addr with A, X, Y and the carry
// flag from r and returns the registers and flags it ends with. The
// routine must end with RTS and leave the program's memory alone.
func Call(addr uint16, r Regs) Regs
