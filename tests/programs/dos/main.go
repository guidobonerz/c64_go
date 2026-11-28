// DOS test: run from a d64 in drive 8. Border green when all checks pass.
package main

import (
	"github.com/guidobonerz/c64_go/c64/dos"
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/mem"
)

var failed bool

func check(n byte, ok bool) {
	if !ok {
		print("FAIL ", n, "\n")
		failed = true
	}
}

func main() {
	hw.VIC.Border = hw.Blue // running
	for i := uint16(0); i < 256; i++ {
		mem.Poke(0xc000+uintptr(i), byte(i))
	}
	err := dos.Save("DATA", 8, 0xc000, 0xc100)
	var buf [40]byte
	_, code := dos.Status(8, buf[:])
	check(1, err == 0 && code == 0)

	mem.Fill(0xc000, 256, 0)
	end, err := dos.Load("DATA", 8, 0xc000)
	check(2, err == 0 && end == 0xc100)
	check(3, mem.Peek(0xc000) == 0 && mem.Peek(0xc080) == 0x80 && mem.Peek(0xc0ff) == 0xff)

	f, err := dos.Open(2, 8, 2, "SEQ,S,W")
	check(4, err == 0)
	f.WriteString("HELLO")
	f.Close()
	f, err = dos.Open(2, 8, 2, "SEQ,S,R")
	check(5, err == 0)
	n := f.Read(buf[:])
	f.Close()
	check(6, n == 5 && buf[0] == 'H' && buf[4] == 'O' && f.EOF())

	// byte by byte, and nothing after the last one
	f, _ = dos.Open(2, 8, 2, "SEQ,S,R")
	got := byte(0)
	for {
		c, ok := f.Get()
		if !ok {
			break
		}
		buf[got] = c
		got++
	}
	f.Close()
	check(13, got == 5 && buf[0] == 'H' && buf[4] == 'O')
	// commands made of parts
	check(14, dos.Rename(8, "SEQ", "SEQ2") == 0)
	_, code = dos.Status(8, buf[:])
	check(15, code == 0)
	check(16, dos.CommandArg(8, "R0:SEQ=", "SEQ2") == 0)
	n, code = dos.Status(8, buf[:])
	check(17, code == 0 && n == 12 && string(buf[:n]) == "00, OK,00,00")

	d, err := dos.OpenDir(3, 8)
	check(7, err == 0)
	var e dos.DirEntry
	files := 0
	sawData, sawSeq := false, false
	for d.Next(&e) {
		files++
		name := e.NameString()
		if name == "DATA" && e.Type[0] == 'P' {
			sawData = true
		}
		if name == "SEQ" && e.Type[0] == 'S' {
			sawSeq = true
		}
	}
	d.Close()
	check(8, files >= 3 && sawData && sawSeq && d.Free > 600)

	check(9, dos.Scratch(8, "SEQ") == 0)
	_, code = dos.Status(8, buf[:])
	check(10, code < 20) // 00 or 01, FILES SCRATCHED
	d, _ = dos.OpenDir(3, 8)
	for d.Next(&e) {
		if e.NameString() == "SEQ" {
			check(12, false)
		}
	}
	d.Close()

	_, err = dos.Load("NOPE", 8, 0xc000)
	check(11, err == 4)

	if failed {
		hw.VIC.Border = hw.Red
	} else {
		println("ALL OK")
		hw.VIC.Border = hw.Green
	}
	for {
	}
}
