// End-to-end test of c64/wic64 against the WiC64 of mimic (no network):
// detection, version, echo with a response read in pieces, errors.
// Border green = all passed; the number of the first failing check is at
// $07C0, the number of checks at $07C2.
package main

import (
	"unsafe"

	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/mem"
	"github.com/guidobonerz/c64_go/c64/wic64"
)

var test, fails byte

func check(ok bool) {
	test++
	mem.Poke(0x07c2, test)
	if !ok {
		if fails == 0 {
			mem.Poke(0x07c0, test)
		}
		fails++
		print("FAIL ", test, "\n")
	}
}

// is reports whether buf starts with the bytes of text.
func is(buf []byte, text string) bool {
	for i := 0; i < len(text); i++ {
		c := text[i]
		if buf[i] != c {
			return false
		}
	}
	return true
}

const text = "the quick brown fox jumps over the lazy dog, twice: " +
	"the quick brown fox jumps over the lazy dog"

var (
	buf   [128]byte
	again = [5]byte{'a', 'g', 'a', 'i', 'n'}
	ascii = [5]byte{'g', 'o', '_', '6', '4'}
)

func main() {
	hw.VIC.Border = hw.Blue // running
	data := unsafe.Slice(unsafe.StringData(text), len(text))
	// 1-2: a WiC64 answers; its version
	check(wic64.Present())
	n, err := wic64.Version(buf[:])
	check(err == 0 && n == 5 && is(buf[:], "2.1.0"))
	// 3: echo
	n, err = wic64.Echo(data, buf[:])
	check(err == 0 && n == uint16(len(text)) && is(buf[:], text))
	// 4-6: a response read in pieces; the rest is dropped by the next request
	n, err = wic64.Request(wic64.CmdEcho, data)
	check(err == 0 && n == uint16(len(text)))
	check(wic64.Read(buf[:10]) == 10 &&
		is(buf[:], "the quick ") &&
		wic64.Remaining() == uint16(len(text))-10 &&
		wic64.Read(buf[:20]) == 20 &&
		is(buf[:], "brown fox jumps over"))
	n, err = wic64.Echo(again[:], buf[:])
	check(err == 0 && n == 5 && buf[0] == 'a' && buf[4] == 'n' && wic64.Remaining() == 0)
	// 7: an empty payload and an empty response
	n, err = wic64.Echo(nil, buf[:])
	check(err == 0 && n == 0)
	// 8: text is sent as ASCII: small letters, the underscore
	n, err = wic64.RequestString(wic64.CmdEcho, "Go_64")
	check(err == 0 && n == 5 && wic64.Read(buf[:]) == 5 && string(buf[:5]) == string(ascii[:]))
	// 9-10: without a network: no connection, and the text for it
	_, err = wic64.HTTPGet("http://example.org/", buf[:])
	check(err == wic64.ErrConnection && !wic64.IsConnected())
	n, _ = wic64.StatusMessage(buf[:])
	check(n > 3 && n <= 40)
	// 11: the default server; an unknown command
	n, _ = wic64.Server(buf[:])
	_, err = wic64.Command(0x7f, nil, buf[8:])
	check(n > 7 && buf[0] == 'h' && buf[1] == 't' && buf[3] == 'p' && buf[4] == ':' && buf[6] == '/' &&
		err == wic64.ErrClient)
	if fails == 0 {
		hw.VIC.Border = hw.Green
	} else {
		hw.VIC.Border = hw.Red
	}
	for {
	}
}
