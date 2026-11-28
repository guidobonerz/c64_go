//go:build !c64

package gfxcircle

// Use is called by gfx.Circle: a program that calls it gets the assembly for it
// (see c64/gfx/gfx.rat). It does nothing else.
func Use() {}
