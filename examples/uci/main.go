// UCI: talks to the Ultimate (1541 Ultimate-II+, Ultimate 64) through its
// command interface: who it is, its clock, the current directory with its
// entries, and a small file that is written and read back.
//
// The command interface must be enabled in the menu of the Ultimate. In
// mimic: mimic --machine c64 --option uci=on --uci-dir <folder>
package main

import (
	"github.com/guidobonerz/c64_go/c64/kernal"
	"github.com/guidobonerz/c64_go/c64/text"
	"github.com/guidobonerz/c64_go/c64/uci"
)

var buf [80]byte

// show prints a label and text from the Ultimate (ASCII).
func show(label string, b []byte) {
	text.Print(label)
	for _, c := range b {
		if c >= 'a' && c <= 'z' {
			c -= 0x20
		}
		kernal.Chrout(c)
	}
	text.Println("")
}

func main() {
	if !uci.Present() {
		text.Println("NO ULTIMATE COMMAND INTERFACE.")
		return
	}
	if n, err := uci.Hardware(buf[:]); err == 0 {
		show("HARDWARE: ", buf[:n])
	}
	if n, err := uci.Identify(buf[:]); err == 0 {
		show("FILES:    ", buf[:n])
	}
	if n, err := uci.Time(buf[:]); err == 0 {
		show("CLOCK:    ", buf[:n])
	}
	if n, err := uci.Path(buf[:]); err == 0 {
		show("PATH:     ", buf[:n])
	}

	// The directory: one entry per packet, an attribute byte and the name.
	text.Println("")
	if uci.OpenDir() == 0 && uci.ReadDir() == 0 {
		shown := 0
		for {
			n := uci.Read(buf[:])
			if n > 1 && shown < 10 {
				if buf[0]&0x10 != 0 {
					show("  <DIR> ", buf[1:n])
				} else {
					show("        ", buf[1:n])
				}
				shown++
			}
			if !uci.Accept() {
				break
			}
		}
	}

	// Write a file, read it back, delete it.
	text.Println("")
	err := uci.Open("go64.txt", uci.ModeWrite|uci.CreateAlways)
	if err == 0 {
		err = uci.FileWriteString("written by go64.")
		uci.Close()
	}
	if err != 0 {
		text.Print("CANNOT WRITE: ERROR ")
		text.PrintUint(uint16(err))
		text.Println("")
		return
	}
	if uci.Open("go64.txt", uci.ModeRead) == 0 {
		if n, err := uci.FileRead(buf[:]); err == 0 {
			show("READ BACK: ", buf[:n])
		}
		uci.Close()
	}
	uci.Delete("go64.txt")
}
