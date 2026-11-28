// Cube3d: a cube that turns on the hires bitmap, without its hidden
// edges. (Draw g3d.Pyramid in place of g3d.Cube for a pyramid, call
// ProjectPerspective in place of Project for a vanishing point.)
//
// Every picture is a new rotation matrix from three angles. There are two
// bitmaps (double buffering): the body is drawn into the one that is not
// on the screen, which is shown when the picture is complete. Neither is
// cleared (8000 bytes): each has the view that was drawn into it last,
// and those edges are drawn again with pen 0 before the new ones.
// RUN/STOP ends.
package main

import (
	"github.com/guidobonerz/c64_go/c64/g3d"
	"github.com/guidobonerz/c64_go/c64/gfx"
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/kernal"
)

// what was drawn into each of the two bitmaps
var points [2][8]g3d.Point
var seen [2][6]byte
var views = [2]g3d.View{
	{Points: points[0][:], Seen: seen[0][:]},
	{Points: points[1][:], Seen: seen[1][:]},
}

func main() {
	gfx.Hires(hw.LightGreen, hw.Black)
	gfx.DoubleBuffer()
	var m g3d.Matrix
	var hidden, ax, ay, az byte
	for !kernal.Stop() {
		view := &views[hidden]
		gfx.Pen = 0
		view.Draw(&g3d.Cube)
		m.SetRotation(ax, ay, az)
		view.Project(&g3d.Cube, &m, 160, 100)
		gfx.Pen = 1
		view.Draw(&g3d.Cube)
		// (no wait for the frame: the change is one store to a register)
		gfx.Flip()
		hidden ^= 1
		ax += 3
		ay += 5
		az++
	}
	gfx.SingleBuffer()
	gfx.Text()
}
