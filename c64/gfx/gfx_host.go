//go:build !c64

package gfx

import "github.com/guidobonerz/c64_go/c64/mem"

// The stand-ins of the assembly for the host (the normal Go toolchain):
// they draw the same pixels into mem.RAM. There is one bitmap on the
// host: Flip does nothing.

func isMC() bool    { return mode&modeMC != 0 }
func isChars() bool { return mode&modeChars != 0 }

func base() uint16 {
	if isChars() {
		return CharsetAddr
	}
	return BitmapAddr
}

func stride() uint16 {
	if isChars() {
		return 128
	}
	return 320
}

func pattern() byte {
	if isMC() {
		return (Pen & 3) * 0x55
	}
	if Pen != 0 {
		return 0xff
	}
	return 0
}

func put(x, y int16, pat byte) {
	if x < 0 || y < 0 || y >= Height() || x >= Width() {
		return
	}
	bit, mask := uint16(x), byte(0x80)>>(uint16(x)&7)
	if isMC() {
		bit = uint16(x) * 2
		mask = 0xc0 >> (bit & 7)
	}
	off := base() + uint16(y)>>3*stride() + bit&^7 + uint16(y)&7
	mem.RAM[off] = mem.RAM[off]&^mask | pat&mask
}

func area(x0, y0, x1, y1 int16, pat byte) {
	x0, y0 = max(x0, 0), max(y0, 0)
	x1, y1 = min(x1, Width()-1), min(y1, Height()-1)
	for j := y0; j <= y1; j++ {
		for i := x0; i <= x1; i++ {
			put(i, j, pat)
		}
	}
}

func abs(v int16) int16 {
	if v < 0 {
		return -v
	}
	return v
}

func setMode(m byte) { mode = m }
func show()          {}
func double()        {}

// Text returns to the text screen at $0400.
func Text() {}

// Flip shows what was drawn since DoubleBuffer or the last Flip.
func Flip() {}

// SingleBuffer ends double buffering.
func SingleBuffer() {}

// Clear clears the bitmap or the character set.
func Clear() {
	n := uint16(8000)
	if isChars() {
		n = 2048
	}
	mem.Fill(uintptr(base()), n, 0)
}

func colors(v byte)         { mem.Fill(MatrixAddr, 1000, v) }
func fill1000(page, v byte) { mem.Fill(uintptr(page)<<8, 1000, v) }
func cell(col, row, v byte) { mem.RAM[MatrixAddr+uint16(row)*40+uint16(col)] = v }

func chars(color, rest byte) {
	mem.Fill(MatrixAddr, 1000, 0)
	mem.Fill(0xd800, 1000, rest)
	c := byte(0)
	off := uint16(CharsRow*40 + CharsCol)
	for row := 0; row < 16; row++ {
		for col := uint16(0); col < 16; col++ {
			mem.RAM[MatrixAddr+off+col] = c
			mem.RAM[0xd800+off+col] = color
			c++
		}
		off += 40
	}
}

func koala(p *byte) {}

// Plot sets a pixel with Pen; pixels outside the screen are ignored.
func Plot(x, y int16) { put(x, y, pattern()) }

// Point reports whether a pixel is set; false outside the screen.
func Point(x uint16, y byte) bool {
	if x >= uint16(Width()) || int16(y) >= Height() {
		return false
	}
	bit, mask := x, byte(0x80)>>(x&7)
	if isMC() {
		bit = x * 2
		mask = 0xc0 >> (bit & 7)
	}
	off := base() + uint16(y>>3)*stride() + bit&^7 + uint16(y&7)
	return mem.RAM[off]&mask != 0
}

// Line draws a line with Pen (Bresenham), both ends included.
func Line(x0, y0, x1, y1 int16) {
	pat := pattern()
	fast = 0
	if y0 == y1 || x0 == x1 {
		area(min(x0, x1), min(y0, y1), max(x0, x1), max(y0, y1), pat)
		return
	}
	dx := abs(x1 - x0)
	dy := -abs(y1 - y0)
	sx, sy := int16(1), int16(1)
	if x0 > x1 {
		sx = -1
	}
	if y0 > y1 {
		sy = -1
	}
	err := dx + dy
	for {
		put(x0, y0, pat)
		if x0 == x1 && y0 == y1 {
			return
		}
		e2 := err + err
		if e2 >= dy {
			err += dy
			x0 += sx
		}
		if e2 <= dx {
			err += dx
			y0 += sy
		}
	}
}

// HLine draws the horizontal line from x0 to x1 (in any order) at y.
func HLine(x0, x1, y int16) { area(min(x0, x1), y, max(x0, x1), y, pattern()) }

// VLine draws the vertical line from y0 to y1 (in any order) at x.
func VLine(x, y0, y1 int16) { area(x, min(y0, y1), x, max(y0, y1), pattern()) }

// FillRect fills a rectangle.
func FillRect(x, y, w, h int16) { area(x, y, x+w-1, y+h-1, pattern()) }

// Rect draws the outline of a rectangle.
func Rect(x, y, w, h int16) {
	r, b, pat := x+w-1, y+h-1, pattern()
	if r < x || b < y {
		return
	}
	area(x, y, r, y, pat)
	area(x, b, r, b, pat)
	area(x, y, x, b, pat)
	area(r, y, r, b, pat)
}

func circle(cx, cy, r int16) {
	pat := pattern()
	x, y := r, int16(0)
	err := 1 - r
	for x >= y {
		put(cx+x, cy+y, pat)
		put(cx+y, cy+x, pat)
		put(cx-y, cy+x, pat)
		put(cx-x, cy+y, pat)
		put(cx-x, cy-y, pat)
		put(cx-y, cy-x, pat)
		put(cx+y, cy-x, pat)
		put(cx+x, cy-y, pat)
		y++
		if err < 0 {
			err += 2*y + 1
		} else {
			x--
			err += 2*(y-x) + 1
		}
	}
}
