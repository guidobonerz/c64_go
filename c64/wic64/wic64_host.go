//go:build !c64

package wic64

// The host has no WiC64: no device answers.

func request(command byte, payload []byte) (err byte) {
	left = 0
	return ErrNoDevice
}

func requestString(command byte, s string) (err byte) {
	left = 0
	return ErrNoDevice
}

func Read(buf []byte) uint16     { return 0 }
func readText(buf []byte) uint16 { return 0 }
