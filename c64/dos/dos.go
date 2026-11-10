// Package dos talks to disk drives through the KERNAL: loading and saving
// memory, sequential files, the command channel and the directory.
//
//	end, err := dos.Load("LEVEL1", 8, 0xc000)
//	f, err := dos.Open(2, 8, 2, "SCORES,S,W")
//	f.WriteString("12345")
//	f.Close()
//	dos.Command(8, "S0:OLDFILE")
//
// Errors are KERNAL error codes (kernal.Err...), 0 means ok. Drive errors
// (file not found on the disk, disk full, ...) are read with Status.
package dos

import "github.com/guidobonerz/c64_go/c64/kernal"

// CommandChannel is the logical file and secondary address of the drive's
// command channel.
const CommandChannel = 15

// Status bits of kernal.Readst.
const (
	StatusEOF     = 0x40
	StatusTimeout = 0x02
	StatusMissing = 0x80
)

// Load loads a file to addr and returns the address after its last byte.
func Load(name string, dev byte, addr uint16) (end uint16, err byte) {
	kernal.Setnam(name)
	kernal.Setlfs(1, dev, 0)
	err, end = kernal.Load(0, addr)
	return end, err
}

// LoadAbs loads a file to the address stored in its first two bytes.
func LoadAbs(name string, dev byte) (end uint16, err byte) {
	kernal.Setnam(name)
	kernal.Setlfs(1, dev, 1)
	err, end = kernal.Load(0, 0)
	return end, err
}

// Save saves start..end-1 as a program file (with start as load address).
func Save(name string, dev byte, start, end uint16) (err byte) {
	kernal.Setnam(name)
	kernal.Setlfs(1, dev, 0)
	return kernal.Save(start, end)
}

// Command sends a DOS command ("S0:NAME", "R0:NEW=OLD", "I0", "V0", "N0:NAME,ID").
func Command(dev byte, cmd string) (err byte) {
	kernal.Setnam(cmd)
	kernal.Setlfs(CommandChannel, dev, CommandChannel)
	err = kernal.Open()
	kernal.Close(CommandChannel)
	return err
}

// Scratch deletes a file.
func Scratch(dev byte, name string) byte {
	var buf [20]byte
	n := copy(buf[:], "S0:")
	n += copy(buf[n:], name)
	return Command(dev, bytesToString(buf[:n]))
}

// Rename renames a file.
func Rename(dev byte, from, to string) byte {
	var buf [40]byte
	n := copy(buf[:], "R0:")
	n += copy(buf[n:], to)
	n += copy(buf[n:], "=")
	n += copy(buf[n:], from)
	return Command(dev, bytesToString(buf[:n]))
}

// Status reads the drive status ("00, OK,00,00") into buf and returns the
// number of bytes and the two-digit error number (0 = ok, 62 = file not
// found, ...).
func Status(dev byte, buf []byte) (n uint16, code byte) {
	kernal.Setnam("")
	kernal.Setlfs(CommandChannel, dev, CommandChannel)
	if kernal.Open() != 0 {
		kernal.Close(CommandChannel)
		return 0, 255
	}
	kernal.Chkin(CommandChannel)
	for {
		c := kernal.Chrin()
		st := kernal.Readst()
		if c == kernal.Return || st&StatusMissing != 0 {
			break
		}
		if n < uint16(len(buf)) {
			buf[n] = c
			n++
		}
		if st != 0 {
			break
		}
	}
	kernal.Clrchn()
	kernal.Close(CommandChannel)
	if n >= 2 {
		code = (buf[0]-'0')*10 + buf[1] - '0'
	}
	return n, code
}

// File is an open logical file.
type File struct {
	lfn byte
	eof bool
}

// Open opens a file: name may carry type and mode ("DATA,S,R", "OUT,S,W").
func Open(lfn, dev, sa byte, name string) (File, byte) {
	kernal.Setnam(name)
	kernal.Setlfs(lfn, dev, sa)
	err := kernal.Open()
	return File{lfn: lfn}, err
}

// Get reads one byte; ok is false at the end of the file.
func (f *File) Get() (b byte, ok bool) {
	if f.eof {
		return 0, false
	}
	if kernal.Chkin(f.lfn) != 0 {
		return 0, false
	}
	b = kernal.Chrin()
	st := kernal.Readst()
	kernal.Clrchn()
	if st&StatusEOF != 0 {
		f.eof = true
	}
	if st&^StatusEOF != 0 {
		f.eof = true
		return 0, false
	}
	return b, true
}

// Read reads up to len(buf) bytes and returns how many it read.
func (f *File) Read(buf []byte) uint16 {
	if f.eof || kernal.Chkin(f.lfn) != 0 {
		return 0
	}
	n := uint16(0)
	for n < uint16(len(buf)) {
		c := kernal.Chrin()
		st := kernal.Readst()
		if st&^StatusEOF != 0 {
			f.eof = true
			break
		}
		buf[n] = c
		n++
		if st&StatusEOF != 0 {
			f.eof = true
			break
		}
	}
	kernal.Clrchn()
	return n
}

// EOF reports whether the end of the file was reached.
func (f *File) EOF() bool { return f.eof }

// Write writes bytes.
func (f *File) Write(data []byte) byte {
	if err := kernal.Chkout(f.lfn); err != 0 {
		return err
	}
	for _, b := range data {
		kernal.Chrout(b)
	}
	kernal.Clrchn()
	return 0
}

// WriteString writes a string.
func (f *File) WriteString(s string) byte {
	if err := kernal.Chkout(f.lfn); err != 0 {
		return err
	}
	for i := 0; i < len(s); i++ {
		kernal.Chrout(s[i])
	}
	kernal.Clrchn()
	return 0
}

// Close closes the file.
func (f *File) Close() { kernal.Close(f.lfn) }

// DirEntry is one line of the directory.
type DirEntry struct {
	Blocks  uint16
	Name    [16]byte
	NameLen byte
	Type    [3]byte
}

// NameString returns the file name.
func (e *DirEntry) NameString() string { return bytesToString(e.Name[:e.NameLen]) }

// Dir reads the directory of a drive.
type Dir struct {
	f      File
	Header DirEntry // disk name (Name) and id (Type)
	Free   uint16   // blocks free, known after the last entry
	done   bool
}

// OpenDir opens the directory ("$") on logical file lfn and reads the
// header line.
func OpenDir(lfn, dev byte) (*Dir, byte) {
	d := &dirState
	*d = Dir{}
	f, err := Open(lfn, dev, 0, "$")
	if err != 0 {
		return d, err
	}
	d.f = f
	d.f.Get() // load address
	d.f.Get()
	if !d.line(&d.Header) {
		d.done = true
	}
	return d, 0
}

var dirState Dir

// Next reads the next entry; it returns false after the last one ("BLOCKS
// FREE", which sets Free).
func (d *Dir) Next(e *DirEntry) bool {
	if d.done {
		return false
	}
	if !d.line(e) {
		d.done = true
		return false
	}
	if e.NameLen == 0 {
		d.Free = e.Blocks
		d.done = true
		return false
	}
	return true
}

// Close closes the directory.
func (d *Dir) Close() { d.f.Close() }

// line parses one BASIC line of the directory listing.
func (d *Dir) line(e *DirEntry) bool {
	*e = DirEntry{}
	lo, ok1 := d.f.Get()
	hi, ok2 := d.f.Get()
	if !ok1 || !ok2 || lo == 0 && hi == 0 {
		return false
	}
	blo, _ := d.f.Get()
	bhi, _ := d.f.Get()
	e.Blocks = uint16(bhi)<<8 | uint16(blo)
	state := 0 // 0 before the name, 1 in the name, 2 after it
	t := byte(0)
	for {
		c, ok := d.f.Get()
		if !ok || c == 0 {
			break
		}
		switch {
		case c == '"':
			state++
		case state == 1:
			if e.NameLen < 16 {
				e.Name[e.NameLen] = c
				e.NameLen++
			}
		case state == 2 && c != ' ' && t < 3:
			e.Type[t] = c
			t++
		}
	}
	return true
}

func bytesToString(b []byte) string {
	if len(b) == 0 {
		return ""
	}
	return unsafeString(&b[0], len(b))
}
