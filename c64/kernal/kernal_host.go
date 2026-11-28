//go:build !c64

package kernal

import (
	"fmt"
	"os"
)

// Host stand-ins: output goes to stdout, input is empty, files fail.

func Chrout(c byte) {
	if c == Return {
		c = '\n'
	}
	fmt.Fprintf(os.Stdout, "%c", c)
}

func Chrin() byte                                  { return Return }
func Getin() byte                                  { return 0 }
func Scnkey()                                      {}
func Stop() bool                                   { return false }
func Plot(row, col byte)                           {}
func Cursor() (row, col byte)                      { return 0, 0 }
func Setlfs(lfn, dev, sa byte)                     {}
func Setnam(name string)                           {}
func Open() byte                                   { return ErrDeviceMissing }
func Close(lfn byte)                               {}
func Chkin(lfn byte) byte                          { return ErrFileNotOpen }
func Chkout(lfn byte) byte                         { return ErrFileNotOpen }
func Clrchn()                                      {}
func Clall()                                       {}
func Readst() byte                                 { return 0x40 }
func Load(verify byte, addr uint16) (byte, uint16) { return ErrDeviceMissing, addr }
func Save(start, end uint16) byte                  { return ErrDeviceMissing }
func Rdtim() (lo, mid, hi byte)                    { return 0, 0, 0 }
func Settim(lo, mid, hi byte)                      {}
func Jiffies() uint16                              { return 0 }
