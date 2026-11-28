//go:build !c64

package uci

// The host has no Ultimate: nothing is present, every command is
// rejected.

func Present() bool                          { return false }
func Begin(target, command byte)             {}
func Put(b byte)                             {}
func PutUint16(v uint16)                     {}
func PutBytes(data []byte)                   {}
func PutString(s string)                     {}
func Push() bool                             { return false }
func Read(buf []byte) uint16                 { return 0 }
func Status(buf []byte) byte                 { return 0 }
func Code() byte                             { return 0 }
func Accept() bool                           { return false }
func Finish(out []byte) (n uint16, err byte) { return 0, ErrRejected }
func run(out []byte) (n uint16, err byte)    { return 0, ErrRejected }
func run0() (err byte)                       { return ErrRejected }
