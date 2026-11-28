//go:build !c64

package conv

func dec(n uint32) byte {
	var d [10]byte
	i := 10
	for {
		i--
		d[i] = byte(n%10) + '0'
		n /= 10
		if n == 0 {
			break
		}
	}
	return byte(copy(scratch[at:], d[i:]))
}

func hex(v uint16, off byte) {
	const digits = "0123456789ABCDEF"
	for i := byte(0); i < 4; i++ {
		scratch[off+i] = digits[v>>12]
		v <<= 4
	}
}

func bin(v uint16) {
	for i := 0; i < 16; i++ {
		scratch[at+i] = '0' + byte(v>>15)
		v <<= 1
	}
}
