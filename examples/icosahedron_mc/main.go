// Icosahedron in multicolour characters: the body of the example
// icosahedron, drawn into a multicolour character set of 16 x 16
// characters (64 x 128 pixels) in the middle of the text screen.
//
// There are two character sets, and each has the view that was drawn into
// it last: its edges are taken away before the next picture is drawn
// there. RUN/STOP ends.
package main

import (
	"github.com/guidobonerz/c64_go/c64/g3d"
	"github.com/guidobonerz/c64_go/c64/gfx"
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/kernal"
)

// The corners are (0, ±b, ±a) and their cyclic turns: 60 from the origin.
// With a vanishing point (ProjectPerspective with depth 127 in place of
// Project) no corner comes further than 62 pixels from the centre, so the
// picture stays in the square at every angle.
const (
	a = 51
	b = 32
)

// The middle of the picture, in hires pixels (View.Draw halves x in
// multicolour).
const (
	centreX = 64
	centreY = 64
)

// An icosahedron: 12 corners, 20 faces (three corners each,
// counter-clockwise seen from outside) and 30 edges (two corners and the
// two faces they belong to).
var icosahedron = g3d.Shape{
	Vertices: [][3]int8{
		{0, -b, -a}, {-b, -a, 0}, {-a, 0, -b}, {0, -b, a}, {-b, a, 0}, {a, 0, -b},
		{0, b, -a}, {b, -a, 0}, {-a, 0, b}, {0, b, a}, {b, a, 0}, {a, 0, b},
	},
	Faces: [][3]byte{
		{0, 1, 2}, {0, 7, 1}, {0, 2, 6}, {0, 6, 5}, {0, 5, 7},
		{1, 8, 2}, {1, 7, 3}, {1, 3, 8}, {2, 4, 6}, {2, 8, 4},
		{3, 7, 11}, {3, 9, 8}, {3, 11, 9}, {4, 10, 6}, {4, 8, 9},
		{4, 9, 10}, {5, 6, 10}, {5, 11, 7}, {5, 10, 11}, {9, 11, 10},
	},
	Edges: [][4]byte{
		{0, 1, 0, 1}, {0, 2, 0, 2}, {0, 5, 3, 4}, {0, 6, 2, 3}, {0, 7, 1, 4},
		{1, 2, 0, 5}, {1, 3, 6, 7}, {1, 7, 1, 6}, {1, 8, 5, 7}, {2, 4, 8, 9},
		{2, 6, 2, 8}, {2, 8, 5, 9}, {3, 7, 6, 10}, {3, 8, 7, 11}, {3, 9, 11, 12},
		{3, 11, 10, 12}, {4, 6, 8, 13}, {4, 8, 9, 14}, {4, 9, 14, 15}, {4, 10, 13, 15},
		{5, 6, 3, 16}, {5, 7, 4, 17}, {5, 10, 16, 18}, {5, 11, 17, 18}, {6, 10, 13, 16},
		{7, 11, 10, 17}, {8, 9, 11, 14}, {9, 10, 15, 19}, {9, 11, 12, 19}, {10, 11, 18, 19},
	},
}

// what was drawn into each of the two character sets
var points [2][12]g3d.Point
var seen [2][20]byte
var views = [2]g3d.View{
	{Points: points[0][:], Seen: seen[0][:]},
	{Points: points[1][:], Seen: seen[1][:]},
}

func main() {
	gfx.MulticolorChars(hw.Black, hw.LightBlue, hw.Blue, hw.White)
	gfx.DoubleBuffer()
	var m g3d.Matrix
	var hidden, ax, ay, az byte
	for !kernal.Stop() {
		view := &views[hidden]
		gfx.Pen = 0
		view.Draw(&icosahedron)
		m.SetRotation(ax, ay, az)
		view.Project(&icosahedron, &m, centreX, centreY)
		gfx.Pen = 1
		view.Draw(&icosahedron)
		// change the character sets between two frames
		hw.WaitFrame()
		gfx.Flip()
		hidden ^= 1
		ax += 2
		ay += 3
		az++
	}
	gfx.SingleBuffer()
	gfx.Text()
}
