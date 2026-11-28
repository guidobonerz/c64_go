//go:build c64

package dos

// push appends s to name; what does not fit is left out.
func push(s string)

// send sends name to the command channel of a drive and empties it.
func send(dev byte) (err byte)

// Command sends a DOS command ("S0:NAME", "R0:NEW=OLD", "I0", "V0", "N0:NAME,ID").
func Command(dev byte, cmd string) (err byte)

// Status reads the drive status ("00, OK,00,00") into buf (at most 255
// bytes) and returns the number of bytes and the two-digit error number
// (0 = ok, 62 = file not found, ...; 255 if the drive does not answer).
func Status(dev byte, buf []byte) (n uint16, code byte)

// Open opens a file: name may carry type and mode ("DATA,S,R", "OUT,S,W").
// If that fails (err is not 0), the file is closed again.
func Open(lfn, dev, sa byte, name string) (f File, err byte)

// Get reads one byte; ok is false at the end of the file or on an error.
func (f *File) Get() (b byte, ok bool)

// Read reads up to len(buf) bytes and returns how many it read.
func (f *File) Read(buf []byte) uint16

// Write writes bytes.
func (f *File) Write(data []byte) (err byte)

// WriteString writes a string.
func (f *File) WriteString(s string) (err byte)

// OpenDir opens the directory ("$") on logical file lfn and reads the
// header line. There is one directory at a time: the result always
// points to the same Dir.
func OpenDir(lfn, dev byte) (*Dir, byte)

// Next reads the next entry into e; it returns false after the last one
// ("BLOCKS FREE", which sets Free).
func (d *Dir) Next(e *DirEntry) bool
