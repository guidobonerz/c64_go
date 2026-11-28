//go:build c64

package uci

// Present reports whether the command interface is there and switched on.
func Present() bool

// Begin starts a command for a target. What is left of the command
// before (unread data, more packets) is dropped.
func Begin(target, command byte)

// Put adds a parameter byte to the command.
func Put(b byte)

// PutUint16 adds a 16-bit parameter (low byte first).
func PutUint16(v uint16)

// PutBytes adds bytes to the command (data to write). A command can have
// 896 bytes in all.
func PutBytes(data []byte)

// PutString adds text to the command (a name), converted to ASCII.
func PutString(s string)

// Push runs the command and waits for the answer. It returns false if
// the interface did not take the command.
func Push() bool

// Read reads the data of the current packet into buf and returns the
// number of bytes. Data that does not fit can be read with another call;
// Accept drops it.
func Read(buf []byte) uint16

// Status reads the status text of the current packet ("00,OK") and
// returns its length.
func Status(buf []byte) byte

// Code returns the number at the start of the status text; 0 if the
// packet has no status (data packets of a longer answer). Uses up the
// status text.
func Code() byte

// Accept accepts the current packet. It returns whether another packet
// follows.
func Accept() bool

// Finish collects the data of all packets in out after Push (what does
// not fit is dropped) and returns its length and the first error.
func Finish(out []byte) (n uint16, err byte)

// run is Push and Finish: it runs the command and collects its answer.
func run(out []byte) (n uint16, err byte)

// run0 is run for a command without data in its answer.
func run0() (err byte)
