// Package unclipped switches off the clipping of c64/gfx, for the whole
// program:
//
//	import "github.com/guidobonerz/c64_go/c64/gfx/unclipped"
//
//	func main() {
//		unclipped.Use()
//		gfx.Hires(hw.White, hw.Black)
//		...
//
// The drawing functions of gfx then do not check anything against the
// screen. Drawing is faster (most for pixels and circles) and the program
// some 300 bytes smaller, but every pixel must be on the screen: one
// outside is written to other memory, which can destroy the program. Empty
// rectangles (w or h not positive) still draw nothing, and gfx.Point still
// answers false outside the screen.
//
// It is the call that counts, not when it runs: a program that contains a
// call of Use is assembled without the checks. On the host (the normal Go
// toolchain) the drawing always clips.
package unclipped

// Feature names what this package does.
const Feature = "gfx-unclipped"
