//go:build !c64

package gfxfline

// Use is called by gfx.FLine: a program that calls it gets the assembly for it
// (see c64/gfx/gfx.rat). It does nothing else.
func Use() {}
