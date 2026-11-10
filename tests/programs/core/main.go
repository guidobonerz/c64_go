// Test program: every check prints its number when it fails; the border
// ends green when all pass, red otherwise.
package main

import "github.com/guidobonerz/c64_go/c64/hw"

var failed bool

func check(n byte, ok bool) {
	if !ok {
		print("FAIL ", n, "\n")
		failed = true
	}
}

type point struct {
	x, y int16
}

func (p *point) add(q point) {
	p.x += q.x
	p.y += q.y
}

func (p point) dot(q point) int16 { return p.x*q.x + p.y*q.y }

type stack struct {
	data [8]uint16
	n    byte
}

func (s *stack) push(v uint16) { s.data[s.n] = v; s.n++ }
func (s *stack) pop() uint16   { s.n--; return s.data[s.n] }

func divmod(a, b uint16) (uint16, uint16) { return a / b, a % b }

func sum(xs []byte) uint16 {
	var s uint16
	for _, x := range xs {
		s += uint16(x)
	}
	return s
}

func maxOf[T int8 | int16 | uint16](a, b T) T {
	if a > b {
		return a
	}
	return b
}

var table = [5]uint16{1, 10, 100, 1000, 10000}
var greeting = "HI"
var squares [16]byte
var counter byte

func init() {
	for i := range squares {
		squares[i] = byte(i * i)
	}
}

func bump() { counter++ }

func classify(n int16) byte {
	switch {
	case n < 0:
		return 1
	case n == 0:
		return 2
	case n < 100:
		return 3
	}
	return 4
}

func main() {
	// 8-bit
	var a, b byte = 200, 100
	check(1, a+b == 44)
	check(2, a-b == 100)
	check(3, b-a == 156)
	check(4, a/7 == 28 && a%7 == 4)
	check(5, a*3 == 88)
	var sa, sb int8 = -100, 7
	check(6, sa/sb == -14 && sa%sb == -2)
	check(7, sa < sb && !(sb < sa) && sa <= -100 && sb >= 7)
	check(8, sa>>2 == -25 && uint8(sa)>>2 == 39)

	// 16-bit
	var x, y uint16 = 50000, 300
	check(10, x+y == 50300 && x-y == 49700)
	check(11, x/y == 166 && x%y == 200)
	check(12, y*y == 24464)
	q, r := divmod(12345, 100)
	check(13, q == 123 && r == 45)
	var i, j int16 = -1234, 56
	check(14, i/j == -22 && i%j == -2 && -i == 1234)
	check(15, i < j && j > i && i != j)
	check(16, x > y && y < x && x >= 50000 && y <= 300)

	// 32-bit
	var big uint32 = 100000
	check(20, big*3 == 300000 && big/7 == 14285 && big%7 == 5)
	var sbig int32 = -70000
	check(21, sbig/1000 == -70 && sbig < 0 && sbig+70000 == 0)

	// shifts
	var s byte = 3
	check(25, 1<<s == 8 && uint16(1)<<(s+8) == 2048 && x>>s == 6250)
	w := uint16(0xabcd)
	check(26, w>>8 == 0xab && w<<4 == 0xbcd0)
	var sh byte = 20
	check(27, uint16(1)<<sh == 0)

	// bit ops
	check(30, a&0x0f == 8 && a|1 == 201 && a^0xff == 55 && a&^8 == 192 && ^a == 55)

	// structs and methods
	p := point{1, 2}
	p.add(point{10, 20})
	check(35, p.x == 11 && p.y == 22)
	check(36, p.dot(point{2, 3}) == 88)
	pp := &p
	pp.x = -5
	check(37, p.x == -5)

	// arrays, slices
	var st stack
	st.push(7)
	st.push(9)
	check(40, st.pop() == 9 && st.pop() == 7 && st.n == 0)
	arr := [6]byte{1, 2, 3, 4, 5, 6}
	check(41, sum(arr[:]) == 21 && sum(arr[2:4]) == 7 && len(arr[1:]) == 5)
	sl := arr[1:4]
	sl[0] = 100
	check(42, arr[1] == 100 && cap(sl) == 5)
	var k byte = 4
	check(43, arr[k] == 5 && table[k-1] == 1000)
	buf := make([]byte, 3)
	n := copy(buf, arr[3:])
	check(44, n == 3 && buf[0] == 4 && buf[2] == 6)

	// strings
	check(50, len(greeting) == 2 && greeting[0] == 'H' && greeting == "HI" && greeting != "HO")
	cnt := 0
	for _, c := range "ABC" {
		if c >= 'A' {
			cnt++
		}
	}
	check(51, cnt == 3)

	// globals and init
	check(55, squares[15] == 225 && table[4] == 10000)

	// control flow
	check(60, classify(-5) == 1 && classify(0) == 2 && classify(50) == 3 && classify(500) == 4)
	total := uint16(0)
	for v := range 10 {
		if v == 3 {
			continue
		}
		if v == 8 {
			break
		}
		total += uint16(v)
	}
	check(61, total == 25)

	// generics, builtins
	check(65, maxOf[int16](-3, 4) == 4 && maxOf[int8](-3, -4) == -3)
	check(66, min(5, 3, 9) == 3 && max(byte(5), 3, 9) == 9)

	// function values
	f := bump
	f()
	f()
	check(70, counter == 2)

	// pointers to globals and unsafe-free poke
	ptr := &table[2]
	*ptr = 42
	check(75, table[2] == 42)

	if failed {
		hw.VIC.Border = hw.Red
	} else {
		println("ALL OK")
		hw.VIC.Border = hw.Green
	}
	for {
	}
}
