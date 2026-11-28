// SD2IEC: lists the root directory of the card in drive 8, then walks
// into its first subdirectory, lists that, and comes back.
//
// Try it in mimic with a folder as the SD card:
// mimic --machine c64 --option drive8=sd2iec --sd2iec-dir <folder>
package main

import (
	"github.com/guidobonerz/c64_go/c64/dos"
	"github.com/guidobonerz/c64_go/c64/sd2iec"
	"github.com/guidobonerz/c64_go/c64/text"
)

const dev = 8

// The first subdirectory that list found.
var (
	sub    [16]byte
	subLen byte
)

// list prints the directory and remembers its first subdirectory.
func list() {
	subLen = 0
	d, err := dos.OpenDir(2, dev)
	if err != 0 {
		text.Print("CANNOT READ THE DIRECTORY: ERROR ")
		text.PrintUint(uint16(err))
		text.Println("")
		return
	}
	var e dos.DirEntry
	for d.Next(&e) {
		text.Print("  ")
		text.PrintUint(e.Blocks)
		text.Print(" ")
		text.Print(e.NameString())
		text.Print(" ")
		text.Println(string(e.Type[:]))
		if subLen == 0 && e.Type[0] == 'D' {
			sub = e.Name
			subLen = e.NameLen
		}
	}
	d.Close()
}

// status prints the status of the drive.
func status() {
	var s [40]byte
	n, _ := sd2iec.Status(dev, s[:])
	text.Println(string(s[:n]))
}

func main() {
	if !sd2iec.Detect(dev) {
		text.Println("DRIVE 8 IS NOT AN SD2IEC")
		return
	}
	sd2iec.Version(dev)
	status()

	sd2iec.CdRoot(dev)
	text.Println("ROOT:")
	list()
	if subLen == 0 {
		text.Println("NO SUBDIRECTORIES")
		return
	}

	// The name came from the directory: the command wants it as it is.
	name := string(sub[:subLen])
	if sd2iec.Cd(dev, name) == 0 && sd2iec.Ok(dev) {
		text.Print(name)
		text.Println(":")
		list() // changes sub, and with it name
		sd2iec.CdParent(dev)
	}
	status()
}
