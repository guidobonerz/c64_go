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
//
// Names are PETSCII, as string literals are. On the C64 the work is
// assembly (dos.rat): a line of the directory is parsed with one change
// of the channel, a file is read and written without one per byte.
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

// name collects a command made of parts (push, send in dos.rat). The
// commands are written in small letters here: those are the unshifted
// PETSCII letters with -charset upper and with -charset mixed.
var (
	name    [40]byte
	nameLen byte
)

// CommandArg sends the DOS command cmd followed by arg ("S0:" and a
// name). Together they can have 40 characters.
func CommandArg(dev byte, cmd, arg string) (err byte) {
	push(cmd)
	push(arg)
	return send(dev)
}

// Scratch deletes a file.
func Scratch(dev byte, name string) byte { return CommandArg(dev, "s0:", name) }

// Rename renames a file.
func Rename(dev byte, from, to string) byte {
	push("r0:")
	push(to)
	push("=")
	push(from)
	return send(dev)
}

// File is an open logical file (dos.rat knows the layout).
type File struct {
	lfn byte
	eof bool
}

// EOF reports whether the end of the file was reached.
func (f *File) EOF() bool { return f.eof }

// Close closes the file.
func (f *File) Close() { kernal.Close(f.lfn) }

// DirEntry is one line of the directory (dos.rat knows the layout).
type DirEntry struct {
	Blocks  uint16   // size in blocks
	Name    [16]byte // the file name, NameLen characters
	NameLen byte
	Type    [3]byte // "PRG", "SEQ", ... (for the header: the disk id)
}

// NameString returns the file name. It is the memory of the entry: the
// next entry read into it changes the string.
func (e *DirEntry) NameString() string { return string(e.Name[:e.NameLen]) }

// Dir reads the directory of a drive (dos.rat knows the layout).
type Dir struct {
	f      File
	Header DirEntry // disk name (Name) and id (Type)
	Free   uint16   // blocks free, known after the last entry
	done   bool
}

// dirState is the one directory that can be open.
var dirState Dir

// Close closes the directory.
func (d *Dir) Close() { d.f.Close() }
