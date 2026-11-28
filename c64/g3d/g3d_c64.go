//go:build c64

package g3d

// The functions of the assembly (g3d.rat).

// Sin returns 127 * the sine of an angle; 256 is a full turn (64 a right
// angle).
func Sin(angle byte) int8

// Cos returns 127 * the cosine of an angle; 256 is a full turn.
func Cos(angle byte) int8

// SetRotation makes m the rotation by ax about the x axis, then ay about
// the y axis, then az about the z axis (256 is a full turn).
func (m *Matrix) SetRotation(ax, ay, az byte)

// TurnX adds a turn about the x axis to what the matrix does.
func (m *Matrix) TurnX(angle byte)

// TurnY adds a turn about the y axis.
func (m *Matrix) TurnY(angle byte)

// TurnZ adds a turn about the z axis.
func (m *Matrix) TurnZ(angle byte)

// Apply returns the corner v (x, y, z) turned.
func (m *Matrix) Apply(v [3]int8) [3]int8

// Project turns the corners of s with m, puts them on the screen around
// (cx, cy) and finds the faces that are seen. Corners and faces beyond
// the room of the view are left out.
func (v *View) Project(s *Shape, m *Matrix, cx, cy int16)

// Draw draws the edges of s that are seen, with gfx.Pen, in the mode of
// c64/gfx that was switched to last. The view must come from a Project of
// the same shape.
//
// With pen 0 this takes the picture away again, and fast: it clears the
// bytes of the bitmap that the edges run through, so pixels of other
// things within the same eight are gone too. Take all bodies away first,
// then draw them all.
//
// In the multicolour modes the corners are still in hires pixels (a body
// around x = 160 is in the middle of the bitmap), and a line goes from
// x / 2 to x / 2, so that the body keeps its shape. There, taking away
// draws the lines with pen 0, pixel by pixel.
func (v *View) Draw(s *Shape)

func (v *View) projectP(s *Shape, m *Matrix, cx, cy int16, depth byte)
