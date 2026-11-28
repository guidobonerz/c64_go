//go:build !c64

package g3dpersp

// Use is called by View.ProjectPerspective of c64/g3d: a program that
// calls it gets the assembly for it (see c64/g3d/g3d.rat). It does nothing
// else.
func Use() {}
