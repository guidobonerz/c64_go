// Test of c64/g3d: the sine, the rotation matrix, the corners on the
// screen and the faces that are seen, against the numbers of the Rust
// version (c64_rust: g3d::tests::reference_values), and the edges on the
// bitmap and in a hires character set. (In multicolour: the program in
// mc.) Border green when all checks pass; the numbers of the failing
// checks are printed.
package main

import (
	"github.com/guidobonerz/c64_go/c64/g3d"
	"github.com/guidobonerz/c64_go/c64/gfx"
	"github.com/guidobonerz/c64_go/c64/hw"
)

//c64:at $6000
var bmp [8000]byte

//c64:at $4000
var mtx [1000]byte

//c64:at $4800
var cs [2048]byte

//c64:at $5000
var cs2 [2048]byte

var fails [16]byte
var nfails byte

func check(n byte, ok bool) {
	if !ok && nfails < 16 {
		fails[nfails] = n
		nfails++
	}
}

var refMatrix = g3d.Matrix{56, 106, 38, -42, 59, -102, -105, 33, 62}
var refPoints = [8]g3d.Point{{X: 74, Y: 63}, {X: 122, Y: 100}, {X: 165, Y: 13}, {X: 213, Y: 49}, {X: 107, Y: 151}, {X: 155, Y: 187}, {X: 198, Y: 100}, {X: 246, Y: 137}}
var refSeen = [6]bool{true, false, false, true, true, false}
var refPerspective = [8]g3d.Point{{X: 73, Y: 62}, {X: 131, Y: 100}, {X: 166, Y: 1}, {X: 203, Y: 59}, {X: 92, Y: 166}, {X: 156, Y: 177}, {X: 217, Y: 100}, {X: 245, Y: 136}}

// Lines in the top four cell rows: x0, y0, x1, y1.
var lines = [15][4]int16{
	// flat ones that start at every kind of bit of a byte
	{0, 4, 60, 20},
	{3, 10, 61, 20},
	{7, 12, 200, 25},
	{64, 5, 71, 7},
	{129, 31, 255, 0},
	{22, 1, 21, 0},
	{10, 2, 250, 30},
	{250, 2, 10, 30},
	{10, 30, 250, 2},
	{100, 1, 110, 31},
	{110, 1, 100, 31},
	{100, 31, 110, 1},
	{50, 0, 81, 31},
	{5, 5, 6, 7},
	{290, 0, 319, 31},
}

// The same in the top four cell rows of the square of a character set.
var charLines = [14][4]int16{
	{0, 4, 60, 20},
	{3, 10, 61, 20},
	{7, 12, 120, 25},
	{64, 5, 71, 7},
	{127, 31, 0, 0},
	{22, 1, 21, 0},
	{10, 2, 120, 30},
	{120, 2, 10, 30},
	{10, 30, 120, 2},
	{100, 1, 110, 31},
	{110, 1, 100, 31},
	{100, 31, 110, 1},
	{50, 0, 81, 31},
	{5, 5, 6, 7},
}

// Two corners for Matrix.Apply. (Variables: the frozen compiler does not
// clear the elements that are 0 in a literal like [3]int8{100, 0, 0}.)
var corner1 = [3]int8{100, 0, 0}
var corner2 = [3]int8{10, 20, 30}

// The bits that are set in the bytes of b (most of them are 0).
func bits(b []byte) uint16 {
	c := uint16(0)
	for _, v := range b {
		for v != 0 {
			v &= v - 1
			c++
		}
	}
	return c
}

// A sum of the bytes of b (to see that they stay the same).
func sum(b []byte) uint16 {
	s, x := uint16(0), byte(0)
	for i, v := range b {
		s += uint16(v)
		x ^= v + byte(i)
	}
	return s ^ uint16(x)<<8
}

func abs(v int16) uint16 {
	if v < 0 {
		return uint16(-v)
	}
	return uint16(v)
}

var points [8]g3d.Point
var seen [6]byte
var view = g3d.View{Points: points[:], Seen: seen[:]}

var pyramidPoints [5]g3d.Point
var pyramidSeen [5]byte
var pyramid = g3d.View{Points: pyramidPoints[:], Seen: pyramidSeen[:]}

// A wire model of one edge, for the lines.
var wirePoints [2]g3d.Point
var wireShape = g3d.Shape{Vertices: [][3]int8{{0, 0, 0}, {0, 0, 0}}, Edges: [][4]byte{{0, 1, g3d.NoFace, g3d.NoFace}}}
var wire = g3d.View{Points: wirePoints[:]}

// The edge from (x0, y0) to (x1, y1) with a pen.
func edge(x0, y0, x1, y1 int16, pen byte) {
	wirePoints[0] = g3d.Point{X: x0, Y: y0}
	wirePoints[1] = g3d.Point{X: x1, Y: y1}
	gfx.Pen = pen
	wire.Draw(&wireShape)
}

// Whether the corners of the view are those of ref, and the faces that
// are seen those of refSeen.
func same(ref *[8]g3d.Point) bool {
	for i := 0; i < 8; i++ {
		if points[i].X != ref[i].X || points[i].Y != ref[i].Y {
			return false
		}
	}
	for i, s := range refSeen {
		if view.IsSeen(byte(i)) != s {
			return false
		}
	}
	return true
}

// Every line of l drawn as an edge: both ends are set, there are as many
// pixels in the top four cell rows (top) as the longer side has, and pen 0
// takes all of them away again.
func edges(l [][4]int16, top []byte) bool {
	ok := true
	for i := range l {
		x0, y0, x1, y1 := l[i][0], l[i][1], l[i][2], l[i][3]
		edge(x0, y0, x1, y1, 1)
		longer := max(abs(x1-x0), abs(y1-y0))
		ok = ok && gfx.Point(uint16(x0), byte(y0)) && gfx.Point(uint16(x1), byte(y1)) && bits(top) == longer+1
		edge(x0, y0, x1, y1, 0)
		ok = ok && bits(top) == 0
	}
	return ok
}

func numbers() {
	// 1-2: the sine in all four quarters, the cosine
	check(1, g3d.Sin(0) == 0 && g3d.Sin(64) == 127 && g3d.Sin(128) == 0 && g3d.Sin(192) == -127)
	check(2, g3d.Sin(32) == 90 && g3d.Sin(96) == 90 && g3d.Sin(160) == -90 && g3d.Sin(224) == -90 &&
		g3d.Cos(0) == 127 && g3d.Cos(128) == -127 && g3d.Cos(64) == 0)
	// 3: a matrix from three angles; the same turn by turn
	var m g3d.Matrix
	m.SetRotation(20, 40, 230)
	t := g3d.Identity
	t.TurnX(20)
	t.TurnY(40)
	t.TurnZ(230)
	r := g3d.Rotation(20, 40, 230)
	ok := true
	for i := range refMatrix {
		ok = ok && m[i] == refMatrix[i] && t[i] == refMatrix[i] && r[i] == refMatrix[i]
	}
	check(3, ok)
	// a quarter turn about z takes +x to +y; the corner (1, 2, 3) through
	// the matrix
	m.SetRotation(0, 0, 64)
	v := m.Apply(corner1)
	w := refMatrix.Apply(corner2)
	check(3, v[0] >= -1 && v[0] <= 1 && v[1] >= 96 && v[1] <= 100 && v[2] == 0 &&
		w[0] == 30 && w[1] == -18 && w[2] == 11)
}

func cube() {
	// 4-5: the corners of the cube on the screen, and its faces
	view.Project(&g3d.Cube, &refMatrix, 160, 100)
	check(4, same(&refPoints))
	// 6: seen from the front: the front face only
	view.Project(&g3d.Cube, &g3d.Identity, 160, 100)
	check(6, view.IsSeen(0) && !view.IsSeen(1) && !view.IsSeen(2) && !view.IsSeen(3) && !view.IsSeen(4) && !view.IsSeen(5) && !view.IsSeen(6))
	// 7-8: drawn: the front square (corners at 160 +- 55, 100 +- 55) and
	// none of the edges behind it; taken away again with pen 0
	gfx.Hires(hw.White, hw.Black)
	gfx.Pen = 1
	view.Draw(&g3d.Cube)
	check(7, gfx.Point(105, 45) && gfx.Point(215, 155) && gfx.Point(160, 45) && gfx.Point(105, 100) && !gfx.Point(160, 100) && !gfx.Point(104, 44))
	gfx.Pen = 0
	view.Draw(&g3d.Cube)
	check(8, !gfx.Point(105, 45) && !gfx.Point(215, 155) && !gfx.Point(160, 45))
	// 9: turned a little: the edges that meet in the corner at the back
	// (corner 0, behind the three faces that are seen) are not drawn
	gfx.Pen = 1
	var m g3d.Matrix
	m.SetRotation(20, 236, 0)
	view.Project(&g3d.Cube, &m, 160, 100)
	view.Draw(&g3d.Cube)
	check(9, view.IsSeen(0) && view.IsSeen(2) && view.IsSeen(4) &&
		!gfx.Point(uint16(points[0].X), byte(points[0].Y)) && gfx.Point(uint16(points[7].X), byte(points[7].Y)))
	// 10: the pyramid from the front, and from below
	pyramid.Project(&g3d.Pyramid, &g3d.Identity, 160, 100)
	front := !pyramid.IsSeen(0) && pyramid.IsSeen(1) && !pyramid.IsSeen(2) && !pyramid.IsSeen(3) && !pyramid.IsSeen(4)
	m.SetRotation(192, 0, 0)
	pyramid.Project(&g3d.Pyramid, &m, 160, 100)
	check(10, front && pyramid.IsSeen(0))
}

func perspective() {
	// 12-13: with a vanishing point: the corners against the Rust version,
	// the same faces; with depth 0 the corners of the parallel projection;
	// from the front, the front face is larger than the one at the back
	view.ProjectPerspective(&g3d.Cube, &refMatrix, 160, 100, 127)
	check(12, same(&refPerspective))
	view.ProjectPerspective(&g3d.Cube, &refMatrix, 160, 100, 0)
	flat := same(&refPoints)
	view.ProjectPerspective(&g3d.Cube, &g3d.Identity, 160, 100, 127)
	front, back := points[7].X-points[4].X, points[3].X-points[0].X
	check(13, flat && front > 110 && back < 110 && front > back+30)
}

func main() {
	numbers()
	cube()
	perspective()
	// 11: the lines of the edges, which have loops of their own: for
	// every kind (flat and steep, down and up, both orders of the ends,
	// beyond x = 255) both ends are set, there are as many pixels as the
	// longer side has, and pen 0 takes all of them away again
	gfx.Clear()
	check(11, edges(lines[:], bmp[:4*320]))
	// 14-15: the same in a hires character set; an edge that leaves the
	// square
	gfx.HiresChars(hw.White, hw.Black)
	second := sum(cs2[:])
	screen := sum(mtx[:])
	check(14, edges(charLines[:], cs[:4*128]))
	edge(-30, 20, 150, 90, 1)
	check(15, bits(cs[:]) > 100 && sum(cs2[:]) == second && sum(mtx[:]) == screen)
	// 17: the hires bitmap again: all of its 320 x 200, and the character
	// set is not drawn into
	chars := sum(cs[:])
	gfx.Hires(hw.White, hw.Black)
	edge(0, 160, 250, 190, 1)
	edge(300, 199, 319, 180, 1)
	check(17, gfx.Point(250, 190) && gfx.Point(0, 160) && gfx.Point(319, 180) && gfx.Point(300, 199) && sum(cs[:]) == chars)
	gfx.Text()
	for i := byte(0); i < nfails; i++ {
		print("FAIL ", fails[i], "\n")
	}
	if nfails == 0 {
		hw.VIC.Border = hw.Green
	} else {
		hw.VIC.Border = hw.Red
	}
}
