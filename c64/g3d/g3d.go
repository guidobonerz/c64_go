// Package g3d draws bodies in three dimensions on the screens of c64/gfx:
// corners, edges and faces, turned by a rotation matrix and drawn without
// the edges that are hidden.
//
//	gfx.Hires(hw.White, hw.Black)
//	var m g3d.Matrix
//	m.SetRotation(20, 40, 0)                 // angles: 256 is a full turn
//	view.Project(&g3d.Cube, &m, 160, 100)    // the corners on the screen
//	view.Draw(&g3d.Cube)                     // the edges that are seen
//
// with a view that has room for the corners and faces of the body:
//
//	var points [8]g3d.Point
//	var seen [6]byte
//	var view = g3d.View{Points: points[:], Seen: seen[:]}
//
// # The numbers
//
// Everything is a signed byte. A corner has the coordinates x (to the
// right), y (up) and z (towards the viewer), each -127 to 127, and must
// not be further than 120 from the origin. In a Matrix and for Sin and
// Cos, 127 is 1.0. View.Project is a parallel projection: a corner lands x
// to the right of the centre and y above it, one pixel for each unit,
// whatever its depth. View.ProjectPerspective has a vanishing point: what
// is further away is smaller.
//
// # Hidden edges
//
// A Shape names, for every edge, the two faces it belongs to. A face is
// seen when its front points to the viewer, and an edge is drawn when one
// of its faces is seen. That removes exactly the hidden edges of a convex
// body (a cube, a pyramid, a prism). A body with dents shows the edges of
// all faces that point to the viewer, also where another part is in front
// of them. An edge without faces (NoFace) is always drawn: a shape with no
// faces is a wire model.
//
// # Moving pictures
//
// Clearing the bitmap takes five frames. To move a body, draw it again
// with gfx.Pen = 0 from the View it was drawn with, then draw the next
// view (examples/cube3d). Taking away clears whole bytes of the bitmap
// along the edges (see View.Draw).
//
// # Memory
//
// The multiplications use a table of squares, the corners a work area and
// the perspective a table: 2.5 KB of RAM at $9600-$9FFF, filled when the
// first function of this package runs. Keep it free, and do not call this
// package from an interrupt handler while the main program is in it.
//
// # Faster lines
//
// The package c64/g3d/fastlines makes the flat lines of the edges faster,
// for 180 bytes more in the program.
//
// All of it is assembly (g3d.rat), with line loops of its own for the
// edges (g3d_line.rat); lines that leave the screen, and horizontal and
// vertical ones, are those of gfx.Line.
package g3d

import (
	"github.com/guidobonerz/c64_go/c64/g3d/fastlines"
	"github.com/guidobonerz/c64_go/c64/g3d/internal/g3dpersp"
	"github.com/guidobonerz/c64_go/c64/gfx"
)

// (c64/g3d/fastlines and c64/gfx are imported so that their assembly
// comes before the routines here, which ask for their definitions and
// draw with the pen and the lines of gfx.)
const (
	_ = fastlines.Feature
	_ = gfx.BitmapAddr
)

// NoFace is the face number of an edge that has no (second) face.
const NoFace = 0xff

// The table of squares, the work area of the corners and the table of the
// perspective: placed (not loaded), so that the compiler checks that the
// program ends below it.
//
//c64:at $9600
var tables [2560]byte

// Work registers of the assembly, next to those of the runtime.
//
//c64:zp
var wt [8]byte

//c64:zp
var wr [8]byte

//c64:zp
var p3 uint16

// The arguments of the routines inside (g3d.rat: g3d_project, g3d_faces,
// g3d_edges).
var pa [11]byte
var fa [7]byte
var ea [7]byte

// Matrix is a rotation: three rows of three numbers, 127 is 1.0. Row 0
// gives the x of a turned corner, row 1 its y and row 2 its z.
type Matrix [9]int8

// Identity leaves every corner where it is.
var Identity = Matrix{127, 0, 0, 0, 127, 0, 0, 0, 127}

// Rotation returns the rotation by ax about the x axis, then ay about the
// y axis, then az about the z axis (256 is a full turn). Make a new matrix
// from the angles for every picture: one that is turned on and on
// collects the rounding of every step. (m.SetRotation does the same in
// place, without copying a matrix.)
func Rotation(ax, ay, az byte) Matrix {
	var m Matrix
	m.SetRotation(ax, ay, az)
	return m
}

// Point is a corner on the screen.
type Point struct {
	X, Y int16
}

// Shape is a body: its corners, faces and edges. Up to 64 corners, 127
// faces and 255 edges. (g3d.rat knows the layout.)
type Shape struct {
	// The corners: x (right), y (up), z (towards the viewer).
	Vertices [][3]int8
	// For each face three of its corners, counter-clockwise when one
	// looks at the face from outside the body.
	Faces [][3]byte
	// For each edge its two corners and the two faces it belongs to
	// (NoFace where there is none).
	Edges [][4]byte
}

// Cube is a cube with edges of 110, around the origin. Its faces: 0 front
// (+z), 1 back, 2 right (+x), 3 left, 4 top (+y), 5 bottom.
var Cube = Shape{
	Vertices: [][3]int8{
		{-55, -55, -55}, {55, -55, -55}, {-55, 55, -55}, {55, 55, -55},
		{-55, -55, 55}, {55, -55, 55}, {-55, 55, 55}, {55, 55, 55},
	},
	Faces: [][3]byte{{4, 5, 7}, {1, 0, 2}, {1, 3, 7}, {0, 4, 6}, {2, 6, 7}, {0, 1, 5}},
	Edges: [][4]byte{
		{0, 1, 1, 5}, {2, 3, 1, 4}, {4, 5, 0, 5}, {6, 7, 0, 4},
		{0, 2, 1, 3}, {1, 3, 1, 2}, {4, 6, 0, 3}, {5, 7, 0, 2},
		{0, 4, 3, 5}, {1, 5, 2, 5}, {2, 6, 3, 4}, {3, 7, 2, 4},
	},
}

// Pyramid is a pyramid on a square base of 120, 110 high. Its faces: 0
// the base, 1 front, 2 right, 3 back, 4 left.
var Pyramid = Shape{
	Vertices: [][3]int8{{-60, -45, 60}, {60, -45, 60}, {60, -45, -60}, {-60, -45, -60}, {0, 65, 0}},
	Faces:    [][3]byte{{0, 3, 2}, {0, 1, 4}, {1, 2, 4}, {2, 3, 4}, {3, 0, 4}},
	Edges: [][4]byte{
		{0, 1, 0, 1}, {1, 2, 0, 2}, {2, 3, 0, 3}, {3, 0, 0, 4},
		{0, 4, 4, 1}, {1, 4, 1, 2}, {2, 4, 2, 3}, {3, 4, 3, 4},
	},
}

// View is a body as it is seen: the places of its corners on the screen,
// and which of its faces show their front. Give it room for both (up to
// 64 corners and 127 faces):
//
//	var points [8]g3d.Point
//	var seen [6]byte
//	var view = g3d.View{Points: points[:], Seen: seen[:]}
//
// (g3d.rat knows the layout.)
type View struct {
	// The corners on the screen, after Project.
	Points []Point
	// For each face 1 if it shows its front, after Project.
	Seen []byte
}

// ProjectPerspective is Project with a vanishing point: what is further
// away is smaller. depth (0 to 127) says how much: the viewer is
// 256 * 128 / depth units in front of the origin (256 for 127, 512 for
// 64), and what is at the origin keeps its size. With 0 this is Project.
//
// A corner at depth z (towards the viewer) is drawn
// 256 / (256 - z * depth / 128) times as far from the centre: up to twice
// for the nearest corners. The picture of a body must stay less than 256
// pixels wide and high.
func (v *View) ProjectPerspective(s *Shape, m *Matrix, cx, cy int16, depth byte) {
	g3dpersp.Use()
	v.projectP(s, m, cx, cy, depth)
}

// IsSeen reports whether face showed its front in the last Project.
func (v *View) IsSeen(face byte) bool {
	return uint16(face) < uint16(len(v.Seen)) && v.Seen[face] != 0
}
