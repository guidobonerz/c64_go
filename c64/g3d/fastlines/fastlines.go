// Package fastlines makes the lines of c64/g3d faster, for the whole
// program:
//
//	import "github.com/guidobonerz/c64_go/c64/g3d/fastlines"
//
//	func main() {
//		fastlines.Use()
//		...
//
// The flat lines of the edges (more wide than high) on the hires screens
// are then drawn with a piece of code for each bit of a byte: 29 cycles a
// pixel in place of 38, for 180 bytes more in the program.
//
// It is the call that counts, not when it runs: a program that contains a
// call of Use is assembled with the longer code.
package fastlines

// Feature names what this package does.
const Feature = "g3d-fast"
