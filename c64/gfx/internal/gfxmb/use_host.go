//go:build !c64

package gfxmb

// Use is called by gfx.Multicolor and gfx.ShowKoala: a program that calls it gets the assembly for it
// (see c64/gfx/gfx.rat). It does nothing else.
func Use() {}
