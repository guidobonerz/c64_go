//go:build c64

package mem

import "unsafe"

// Poke writes a byte to memory.
func Poke(addr uintptr, v byte) { *(*byte)(unsafe.Pointer(addr)) = v }

// Peek reads a byte from memory.
func Peek(addr uintptr) byte { return *(*byte)(unsafe.Pointer(addr)) }

// PeekWord reads a little-endian 16-bit word.
func PeekWord(addr uintptr) uint16 { return *(*uint16)(unsafe.Pointer(addr)) }

// PokeWord writes a little-endian 16-bit word.
func PokeWord(addr uintptr, v uint16) { *(*uint16)(unsafe.Pointer(addr)) = v }

// Bytes returns the memory at addr as a slice.
func Bytes(addr uintptr, n uint16) []byte {
	return unsafe.Slice((*byte)(unsafe.Pointer(addr)), n)
}

// Copy copies n bytes from src to dst, front to back (mem.rat).
func Copy(dst, src uintptr, n uint16)

// Fill sets n bytes at dst to v (mem.rat).
func Fill(dst uintptr, n uint16, v byte)
