//go:build !c64

package gfxhb

// Use is called by gfx.Hires: a program that calls it gets the assembly for it
// (see c64/gfx/gfx.rat). It does nothing else.
func Use() {}
