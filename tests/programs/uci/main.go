// End-to-end test of c64/uci against the Ultimate command interface of
// mimic (the folder root as the storage, no network): detection,
// identification, echo, reading and writing files, directories, errors.
// Border green = all passed; the number of the first failing check is at
// $07C0, the number of checks at $07C2.
package main

import (
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/mem"
	"github.com/guidobonerz/c64_go/c64/uci"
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

// startsWith reports whether the n bytes in buf start with text. The
// capitals of the source are the capitals of ASCII; with small set, they
// are compared as small letters.
func startsWith(buf []byte, n uint16, text string, small bool) bool {
	if n < uint16(len(text)) {
		return false
	}
	for i := 0; i < len(text); i++ {
		c := text[i]
		if small && c >= 'A' && c <= 'Z' {
			c += 0x20
		}
		if buf[i] != c {
			return false
		}
	}
	return true
}

var (
	buf  [64]byte
	abc  = [3]byte{'a', 'b', 'c'}
	data = [5]byte{'B', 'y', 't', 'e', 's'}
)

func main() {
	hw.VIC.Border = hw.Blue // running
	// 1: the interface is there
	check(uci.Present())
	if !uci.Present() {
		hw.VIC.Border = hw.Red
		return
	}
	// 2-3: identification of the targets
	n, _ := uci.Identify(buf[:])
	check(startsWith(buf[:], n, "ULTIMATE-II DOS", false))
	n, _ = uci.NetIdentify(buf[:])
	m, _ := uci.ControlIdentify(buf[40:])
	check(startsWith(buf[:], n, "ULTIMATE-II NETWORK", false) && startsWith(buf[40:], m, "CONTROL TARGET", false))
	// 4: echo returns the whole command; the steps by hand, with the status
	n, err := uci.Request(uci.DOS1, 0xf0, abc[:], buf[:])
	check(err == 0 && n == 5 && buf[0] == 1 && buf[1] == 0xf0 && buf[2] == 'a' && buf[3] == 'b' && buf[4] == 'c')
	uci.Begin(uci.DOS1, 0x01)
	pushed := uci.Push()
	n = uci.Read(buf[:])
	s := uci.Status(buf[40:])
	more := uci.Accept()
	check(pushed && n > 10 && startsWith(buf[40:], uint16(s), "00,OK", false) && !more)
	// 6-9: read a file, whole and in two parts
	check(uci.Open("hello.txt", uci.ModeRead) == 0)
	n, _ = uci.FileRead(buf[:])
	size, err := uci.FileSize()
	check(n == 23 && startsWith(buf[:], n, "HELLO FROM THE ULTIMATE", false) && err == 0 && size == 23)
	check(uci.Seek(6) == 0)
	n, err = uci.FileRead(buf[:4])
	m, err2 := uci.FileRead(buf[4:])
	check(err == 0 && n == 4 && startsWith(buf[:], n, "FROM", false) &&
		err2 == 0 && m == 13 && startsWith(buf[4:], m, " THE ULTIMATE", false) && uci.Close() == 0)
	// 10: a file that is not there (the firmware says 82, mimic 88)
	err = uci.Open("missing.txt", uci.ModeRead)
	check(err == uci.ErrFileNotFound || err == uci.ErrNoInformation)
	// 11-12: write a file (text as ASCII, bytes as they are), read it
	// back, delete it
	check(uci.Open("fresh.txt", uci.ModeWrite|uci.CreateAlways) == 0 &&
		uci.FileWriteString("Written by go64, ") == 0 &&
		uci.FileWrite(data[:]) == 0 &&
		uci.Close() == 0)
	ok := uci.Open("fresh.txt", uci.ModeRead) == 0
	n, err = uci.FileRead(buf[:])
	check(ok && err == 0 && n == 22 &&
		startsWith(buf[:], n, "WRITTEN BY GO64, ", true) &&
		buf[17] == 'B' && buf[18] == 'y' && buf[21] == 's' &&
		uci.Close() == 0 &&
		uci.Delete("fresh.txt") == 0 &&
		uci.Open("fresh.txt", uci.ModeRead) != 0)
	// 13-14: directories
	n, _ = uci.Path(buf[:])
	check(n >= 1 && buf[0] == '/' && uci.Cd("SUB") == 0)
	ok = uci.Open("inner.txt", uci.ModeRead) == 0
	n, err = uci.FileRead(buf[:])
	check(ok && err == 0 && n == 6 && startsWith(buf[:], n, "IN SUB", false) &&
		uci.Close() == 0 &&
		uci.Cd("nowhere") != 0 &&
		uci.Cd("/") == 0)
	// 15: the entries of the directory, one per packet: hello.txt and SUB
	files, dirs := byte(0), byte(0)
	if uci.OpenDir() == 0 && uci.ReadDir() == 0 {
		for {
			n = uci.Read(buf[:])
			if n > 1 {
				if buf[0]&0x10 != 0 {
					dirs++
				} else {
					files++
				}
			}
			if !uci.Accept() {
				break
			}
		}
	}
	check(files == 1 && dirs == 1)
	// 16: the clock: "YYYY/MM/DD HH:MM:SS"
	n, _ = uci.Time(buf[:])
	check(n >= 19 && buf[4] == '/' && buf[7] == '/' && buf[13] == ':')
	// 17: network without a network: the interface answers
	_, err = uci.Interfaces()
	check(err == 0)
	if fails == 0 {
		hw.VIC.Border = hw.Green
	} else {
		hw.VIC.Border = hw.Red
	}
	for {
	}
}
