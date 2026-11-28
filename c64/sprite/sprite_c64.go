//go:build c64

package sprite

// Move places sprite n at x (0-511) and y (0-255). The visible screen
// starts at x=24, y=50.
func Move(n byte, x uint16, y byte)

// X returns the x position of sprite n.
func X(n byte) uint16

// flag sets or clears the bit of sprite n in the VIC register $D000+reg.
func flag(reg, n byte, on bool)
