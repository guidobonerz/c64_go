//go:build !c64

package gfxhc

// Use is called by gfx.HiresChars: a program that calls it gets the assembly for it
// (see c64/gfx/gfx.rat). It does nothing else.
func Use() {}
