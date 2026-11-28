// Perspective: a long bar that turns, drawn with a vanishing point: the
// end that points to the viewer is large, the far end small. Hold the
// fire button of joystick 2 to see the same bar without it (a parallel
// projection); RUN/STOP ends.
//
// As in cube3d, there are two bitmaps, and each has the view that was
// drawn into it last: its edges are taken away before the next picture
// is drawn there.
package main

import (
	"github.com/guidobonerz/c64_go/c64/g3d"
	"github.com/guidobonerz/c64_go/c64/gfx"
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/input"
	"github.com/guidobonerz/c64_go/c64/kernal"
)

// How strong the perspective is (0-127): the viewer is 256 units in
// front of the middle of the bar.
const depth = 127

// A bar of 36 x 36 x 170: the corners (x, y, z), the faces (three corners
// each, counter-clockwise seen from outside) and the edges (two corners
// and the two faces they belong to). No corner is further than 89 from
// the origin, so the picture stays on the screen at every angle.
var bar = g3d.Shape{
	Vertices: [][3]int8{
		{-18, -18, -85}, {18, -18, -85}, {-18, 18, -85}, {18, 18, -85},
		{-18, -18, 85}, {18, -18, 85}, {-18, 18, 85}, {18, 18, 85},
	},
	// front (+z), back, right (+x), left, top (+y), bottom
	Faces: [][3]byte{{4, 5, 7}, {1, 0, 2}, {1, 3, 7}, {0, 4, 6}, {2, 6, 7}, {0, 1, 5}},
	Edges: [][4]byte{
		{0, 1, 1, 5}, {2, 3, 1, 4}, {4, 5, 0, 5}, {6, 7, 0, 4},
		{0, 2, 1, 3}, {1, 3, 1, 2}, {4, 6, 0, 3}, {5, 7, 0, 2},
		{0, 4, 3, 5}, {1, 5, 2, 5}, {2, 6, 3, 4}, {3, 7, 2, 4},
	},
}

// what was drawn into each of the two bitmaps
var points [2][8]g3d.Point
var seen [2][6]byte
var views = [2]g3d.View{
	{Points: points[0][:], Seen: seen[0][:]},
	{Points: points[1][:], Seen: seen[1][:]},
}

func main() {
	gfx.Hires(hw.Yellow, hw.Black)
	gfx.DoubleBuffer()
	var m g3d.Matrix
	var hidden, ax, ay byte
	for !kernal.Stop() {
		view := &views[hidden]
		gfx.Pen = 0
		view.Draw(&bar)
		m.SetRotation(ax, ay, 0)
		d := byte(depth)
		if input.Joy(2)&input.Fire != 0 {
			d = 0
		}
		view.ProjectPerspective(&bar, &m, 160, 100, d)
		gfx.Pen = 1
		view.Draw(&bar)
		// change the bitmaps between two frames
		hw.WaitFrame()
		gfx.Flip()
		hidden ^= 1
		ax += 2
		ay += 3
	}
	gfx.SingleBuffer()
	gfx.Text()
}
