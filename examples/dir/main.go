// Dir: lists the directory of drive 8 and the drive status.
package main

import (
	"github.com/guidobonerz/c64_go/c64/dos"
	"github.com/guidobonerz/c64_go/c64/text"
)

func main() {
	d, err := dos.OpenDir(2, 8)
	if err != 0 {
		text.Print("CANNOT OPEN DIRECTORY, ERROR ")
		text.PrintUint(uint16(err))
		text.Println("")
		return
	}
	text.Print("DISK: ")
	text.Println(d.Header.NameString())
	var e dos.DirEntry
	for d.Next(&e) {
		text.PrintUint(e.Blocks)
		text.Print(" ")
		text.Print(e.NameString())
		text.Print(" ")
		text.Println(string(e.Type[:]))
	}
	d.Close()
	text.PrintUint(d.Free)
	text.Println(" BLOCKS FREE")

	var buf [40]byte
	n, _ := dos.Status(8, buf[:])
	text.Println(string(buf[:n]))
}
