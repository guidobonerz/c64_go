// Package input reads the joysticks and the keyboard.
package input

import (
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/kernal"
)

// Joystick bits.
const (
	Up    = 1
	Down  = 2
	Left  = 4
	Right = 8
	Fire  = 16
)

// Joy returns the pressed directions and fire button of port 1 or 2.
func Joy(port byte) byte {
	if port == 1 {
		return ^hw.CIA1.PRB & 0x1f
	}
	return ^hw.CIA1.PRA & 0x1f
}

// Key returns the next key from the keyboard buffer, 0 if there is none.
func Key() byte { return kernal.Getin() }

// WaitKey waits for a key and returns it.
func WaitKey() byte {
	for {
		if k := kernal.Getin(); k != 0 {
			return k
		}
	}
}

// Pressed reports whether the key at a keyboard matrix position is held
// (row = CIA1 port A bit, col = port B bit). Do not use it while the
// KERNAL scans the keyboard in an interrupt with other columns selected.
func Pressed(row, col byte) bool {
	hw.CIA1.PRA = ^(byte(1) << row)
	return hw.CIA1.PRB&(byte(1)<<col) == 0
}
