//go:build !c64

package mem

// RAM stands in for the C64 memory on the host.
var RAM [65536]byte

func Poke(addr uintptr, v byte) { RAM[uint16(addr)] = v }
func Peek(addr uintptr) byte    { return RAM[uint16(addr)] }

func Bytes(addr uintptr, n uint16) []byte {
	end := int(addr) + int(n)
	if end > len(RAM) {
		end = len(RAM)
	}
	return RAM[addr:end]
}

func Copy(dst, src uintptr, n uint16) {
	for i := uint16(0); i < n; i++ {
		RAM[uint16(dst)+i] = RAM[uint16(src)+i]
	}
}

func Fill(dst uintptr, n uint16, v byte) {
	for i := uint16(0); i < n; i++ {
		RAM[uint16(dst)+i] = v
	}
}
