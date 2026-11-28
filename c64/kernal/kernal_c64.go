//go:build c64

package kernal

// Chrout writes a character to the current output channel ($FFD2).
func Chrout(c byte)

// Chrin reads a character from the current input channel ($FFCF).
func Chrin() byte

// Getin reads a key from the keyboard buffer, 0 if none ($FFE4).
func Getin() byte

// Scnkey scans the keyboard ($FF9F).
func Scnkey()

// Stop reports whether RUN/STOP is pressed ($FFE1).
func Stop() bool

// Plot moves the cursor ($FFF0 with carry clear).
func Plot(row, col byte)

// Cursor returns the cursor position ($FFF0 with carry set).
func Cursor() (row, col byte)

// Setlfs sets logical file number, device and secondary address ($FFBA).
func Setlfs(lfn, dev, sa byte)

// Setnam sets the file name ($FFBD).
func Setnam(name string)

// Open opens the file set up with Setlfs/Setnam ($FFC0).
func Open() (err byte)

// Close closes a logical file ($FFC3).
func Close(lfn byte)

// Chkin makes a file the input channel ($FFC6).
func Chkin(lfn byte) (err byte)

// Chkout makes a file the output channel ($FFC9).
func Chkout(lfn byte) (err byte)

// Clrchn restores the default channels ($FFCC).
func Clrchn()

// Clall closes all files ($FFE7).
func Clall()

// Readst returns the I/O status byte ($FFB7).
func Readst() byte

// Load loads (verify=0) or verifies (verify=1) the file set up with
// Setlfs/Setnam to addr (used when the secondary address is 0) and returns
// the end address ($FFD5).
func Load(verify byte, addr uint16) (err byte, end uint16)

// Save saves start..end-1 to the file set up with Setlfs/Setnam ($FFD8).
func Save(start, end uint16) (err byte)

// Rdtim reads the jiffy clock ($FFDE).
func Rdtim() (lo, mid, hi byte)

// Settim sets the jiffy clock ($FFDB).
func Settim(lo, mid, hi byte)

// Jiffies returns the low 16 bits of the jiffy clock (1/60 s). Unlike
// Rdtim and Settim it leaves the interrupt flag as it is (the KERNAL
// routines enable interrupts).
func Jiffies() uint16
