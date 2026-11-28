//go:build c64

package wic64

// request sends a request and receives the head of the response: the
// status (ErrNoDevice if the WiC64 does not answer within wait) and the
// length of the data, which goes to left.
func request(command byte, payload []byte) (err byte)

// requestString is request with text as the payload, converted to ASCII.
func requestString(command byte, s string) (err byte)

// Read reads the next bytes of the response into buf and returns how
// many (fewer than len(buf) at the end of the response).
func Read(buf []byte) uint16

// readText is Read for a response that is text ending with a zero byte,
// which does not count.
func readText(buf []byte) uint16
