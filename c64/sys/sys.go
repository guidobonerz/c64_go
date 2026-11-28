// Package sys has program control: exit to BASIC, the interrupt flag and
// calls into machine code.
package sys

// Regs are the CPU registers for Call. P is the status register after the
// call (carry = bit 0, zero = bit 1, ...); before the call only its carry
// bit is used.
type Regs struct {
	A, X, Y, P byte
}

// Carry reports the carry flag after a call (KERNAL routines report
// errors with it).
func (r Regs) Carry() bool { return r.P&1 != 0 }
