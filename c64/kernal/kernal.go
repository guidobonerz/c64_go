// Package kernal wraps the C64 KERNAL ROM routines.
//
// The functions are thin assembly wrappers (kernal.rat): arguments go to
// the CPU registers as the KERNAL expects them, and routines that report
// errors with the carry flag return the error code (0 = ok).
package kernal

// PETSCII control codes for Chrout.
const (
	Return     = 13
	Clear      = 147
	Home       = 19
	Down       = 17
	Up         = 145
	Left       = 157
	Right      = 29
	RevOn      = 18
	RevOff     = 146
	Lowercase  = 14
	Uppercase  = 142
	Delete     = 20
	ColorBlack = 144
	ColorWhite = 5
	ColorRed   = 28
	ColorGreen = 30
	ColorBlue  = 31
)

// Error codes of Open, Load, Save, Chkin, Chkout.
const (
	ErrTooManyFiles  = 1
	ErrFileOpen      = 2
	ErrFileNotOpen   = 3
	ErrFileNotFound  = 4
	ErrDeviceMissing = 5
	ErrNotInput      = 6
	ErrNotOutput     = 7
	ErrNoName        = 8
	ErrIllegalDevice = 9
)

// Print writes a string with Chrout.
func Print(s string) {
	for i := 0; i < len(s); i++ {
		Chrout(s[i])
	}
}

// Jiffies returns the low 16 bits of the jiffy clock (1/60 s).
func Jiffies() uint16 {
	lo, mid, _ := Rdtim()
	return uint16(mid)<<8 | uint16(lo)
}
