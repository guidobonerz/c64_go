//go:build !c64

package g3d

import "github.com/guidobonerz/c64_go/c64/gfx"

// The stand-ins of the assembly for the host (the normal Go toolchain):
// they give the same numbers and draw the same edges.

// 127 * the sine of the angles 0 to 64 (a quarter turn).
var quarter = [65]int8{
	0, 3, 6, 9, 12, 16, 19, 22, 25, 28, 31, 34, 37, 40, 43, 46, 49, 51, 54, 57, 60, 63, 65, 68, 71,
	73, 76, 78, 81, 83, 85, 88, 90, 92, 94, 96, 98, 100, 102, 104, 106, 107, 109, 111, 112, 113,
	115, 116, 117, 118, 120, 121, 122, 122, 123, 124, 125, 125, 126, 126, 126, 127, 127, 127, 127,
}

// Sin returns 127 * the sine of an angle; 256 is a full turn (64 a right
// angle).
func Sin(angle byte) int8 {
	place := angle & 0x7f
	if place > 64 {
		place = 128 - place
	}
	v := quarter[place]
	if angle >= 0x80 {
		return -v
	}
	return v
}

// Cos returns 127 * the cosine of an angle; 256 is a full turn.
func Cos(angle byte) int8 { return Sin(angle + 64) }

// (sum + 64) / 128, rounded down: a sum of products back to a byte.
func round(sum int16) int8 { return int8((sum + 64) >> 7) }

// SetRotation makes m the rotation by ax about the x axis, then ay about
// the y axis, then az about the z axis (256 is a full turn).
func (m *Matrix) SetRotation(ax, ay, az byte) {
	*m = Identity
	for axis, angle := range [3]byte{ax, ay, az} {
		if angle != 0 {
			m.turn(byte(axis), angle)
		}
	}
}

// TurnX adds a turn about the x axis to what the matrix does.
func (m *Matrix) TurnX(angle byte) { m.turn(0, angle) }

// TurnY adds a turn about the y axis.
func (m *Matrix) TurnY(angle byte) { m.turn(1, angle) }

// TurnZ adds a turn about the z axis.
func (m *Matrix) TurnZ(angle byte) { m.turn(2, angle) }

func (m *Matrix) turn(axis, angle byte) {
	rows := [3][2]int{{3, 6}, {6, 0}, {0, 3}}
	i, j := rows[axis][0], rows[axis][1]
	s, c := int16(Sin(angle)), int16(Cos(angle))
	for k := 0; k < 3; k++ {
		a, b := int16(m[i+k]), int16(m[j+k])
		m[i+k] = round(c*a - s*b)
		m[j+k] = round(s*a + c*b)
	}
}

// Apply returns the corner v (x, y, z) turned.
func (m *Matrix) Apply(v [3]int8) [3]int8 {
	var out [3]int8
	for r := 0; r < 3; r++ {
		sum := int16(0)
		for k := 0; k < 3; k++ {
			sum += int16(m[r*3+k]) * int16(v[k])
		}
		out[r] = round(sum)
	}
	return out
}

// Project turns the corners of s with m, puts them on the screen around
// (cx, cy) and finds the faces that are seen.
func (v *View) Project(s *Shape, m *Matrix, cx, cy int16) { v.projectP(s, m, cx, cy, 0) }

func (v *View) projectP(s *Shape, m *Matrix, cx, cy int16, depth byte) {
	if depth > 127 {
		depth = 127
	}
	scaled := func(n int8, size int16) int16 {
		if n < 0 {
			return -((-int16(n)*size + 64) >> 7)
		}
		return (int16(n)*size + 64) >> 7
	}
	for i := 0; i < len(s.Vertices) && i < len(v.Points); i++ {
		t := m.Apply(s.Vertices[i])
		if depth == 0 {
			v.Points[i] = Point{cx + int16(t[0]), cy - int16(t[1])}
			continue
		}
		// the depth, and the size of what is there (128 is 1.0)
		z := int16(round(int16(t[2]) * int16(depth)))
		size := int16(min(32768/(256-int32(z)), 255))
		v.Points[i] = Point{cx + scaled(t[0], size), cy - scaled(t[1], size)}
	}
	for i := 0; i < len(s.Faces) && i < len(v.Seen); i++ {
		a, b, c := v.Points[s.Faces[i][0]], v.Points[s.Faces[i][1]], v.Points[s.Faces[i][2]]
		left := int32(b.X-a.X) * int32(c.Y-a.Y)
		right := int32(b.Y-a.Y) * int32(c.X-a.X)
		v.Seen[i] = 0
		if left < right {
			v.Seen[i] = 1
		}
	}
}

// Draw draws the edges of s that are seen, with gfx.Pen; in the
// multicolour modes with x halved.
func (v *View) Draw(s *Shape) {
	h := 0
	if w := gfx.Width(); w == 160 || w == 64 {
		h = 1
	}
	for _, e := range s.Edges {
		if e[2] == NoFace || v.IsSeen(e[2]) || (e[3] != NoFace && v.IsSeen(e[3])) {
			p, q := v.Points[e[0]], v.Points[e[1]]
			gfx.Line(p.X>>h, p.Y, q.X>>h, q.Y)
		}
	}
}
