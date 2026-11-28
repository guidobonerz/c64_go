// End-to-end test of c64/sd2iec against the SD2IEC of mimic (drive 8, the
// folder card as its SD card): detection, directories, loading a file
// from a subdirectory, errors. Border green = all passed; the number of
// the first failing check is at $07C0, the number of checks at $07C2.
package main

import (
	"github.com/guidobonerz/c64_go/c64/dos"
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/mem"
	sd "github.com/guidobonerz/c64_go/c64/sd2iec"
)

const dev = 8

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

// memIs reports whether the memory at addr holds text.
func memIs(addr uintptr, text string) bool {
	for i := 0; i < len(text); i++ {
		if text[i] != mem.Peek(addr+uintptr(i)) {
			return false
		}
	}
	return true
}

var (
	s  [40]byte
	b  [8]byte
	xy = [2]byte{'X', 'Y'}
)

func main() {
	hw.VIC.Border = hw.Blue // running
	// 1: it is an SD2IEC
	check(sd.Detect(dev))
	// 2: a file in the root directory
	end, err := dos.Load("top", dev, 0xc000)
	check(err == 0 && end == 0xc004 && memIs(0xc000, "ROOT"))
	// 3-4: into a subdirectory, and a file there
	check(sd.Cd(dev, "sub") == 0 && sd.Check(dev) == 0)
	end, err = dos.Load("data", dev, 0xc100)
	check(err == 0 && end == 0xc110 && memIs(0xc100, "RUST64 ON SD2IEC"))
	// 5: a directory that does not exist: path not found
	check(sd.Cd(dev, "nowhere") == 0 && sd.Check(dev) == sd.ErrPathNotFound)
	// 6: back up; the file of the subdirectory is not here
	check(sd.CdParent(dev) == 0 && sd.Ok(dev))
	dos.Load("data", dev, 0xc200)
	check(sd.Check(dev) == sd.ErrFileNotFound)
	// 8-9: create a directory, enter it by its path, leave, remove it
	check(sd.Mkdir(dev, "fresh") == 0 && sd.Check(dev) == 0)
	check(sd.Cd(dev, "/fresh") == 0 &&
		sd.Check(dev) == 0 &&
		sd.CdRoot(dev) == 0 &&
		sd.Check(dev) == 0 &&
		sd.Rmdir(dev, "fresh") == 0 &&
		sd.Check(dev) == 0 &&
		sd.Cd(dev, "fresh") == 0 &&
		sd.Check(dev) == 39)
	// 10: settings and the version
	ok := sd.HideExtensions(dev, false) == 0 &&
		sd.Check(dev) == 0 &&
		sd.ImagesAs(dev, sd.ImagesAsFiles) == 0 &&
		sd.Check(dev) == 0 &&
		sd.Version(dev) == 0
	n, code := sd.Status(dev, s[:])
	check(ok && code == 3 && n > 10 && string(s[3:9]) == "SD2IEC")
	// 11-12: commands made of parts: deleting a file that is not there
	// deletes nothing (01), renaming one is "file not found" (62)
	check(dos.Scratch(dev, "nofile") == 0 && sd.Check(dev) == 1)
	check(dos.Rename(dev, "nofile", "other") == 0 && sd.Check(dev) == 62)
	// 13-14: the directory of the root: at least two entries, TOP among them
	entries := byte(0)
	top := false
	d, err := dos.OpenDir(2, dev)
	if err == 0 {
		var e dos.DirEntry
		for d.Next(&e) {
			entries++
			if e.NameString() == "TOP" {
				top = true
			}
		}
	}
	d.Close()
	check(entries >= 2)
	check(top)
	// 15: a sequential file, written as text and as bytes
	f, err := dos.Open(2, dev, 2, "note,s,w")
	wrote := err == 0 && f.WriteString("abc") == 0 && f.Write(xy[:]) == 0
	f.Close()
	check(wrote && sd.Check(dev) == 0)
	// 16: read back in one piece: five bytes, and the end of the file
	f, err = dos.Open(2, dev, 2, "note,s,r")
	read := err == 0 && f.Read(b[:]) == 5 && f.EOF()
	f.Close()
	check(read && string(b[:5]) == "ABCXY")
	// 17: read back byte by byte, and nothing after the last one
	f, err = dos.Open(2, dev, 2, "note,s,r")
	bytes := err == 0
	for i := 0; i < 5; i++ {
		c, ok := f.Get()
		if "ABCXY"[i] != c || !ok {
			bytes = false
		}
	}
	_, more := f.Get()
	f.Close()
	check(bytes && !more)
	// 18: and deleted again
	check(dos.Scratch(dev, "note") == 0 && sd.Check(dev) == 1)
	if fails == 0 {
		hw.VIC.Border = hw.Green
	} else {
		hw.VIC.Border = hw.Red
	}
	for {
	}
}
