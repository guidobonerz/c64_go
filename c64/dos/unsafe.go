package dos

import "unsafe"

// unsafeString views bytes as a string without copying (c64_go has no heap
// to copy into).
func unsafeString(p *byte, n int) string { return unsafe.String(p, n) }
