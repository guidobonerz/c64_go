// Package uci talks to the Ultimate command interface (UCI) of the 1541
// Ultimate-II(+) and the Ultimate 64: files on the storage of the
// Ultimate, TCP and UDP sockets, and control of the machine, through four
// I/O registers at $DF1C.
//
// The interface must be switched on in the menu of the Ultimate ("Command
// Interface: Enabled"). Check with Present first: the other functions
// wait for the answer of the Ultimate and never return without one.
//
//	if uci.Present() {
//		uci.Open("/Usb0/scores.txt", uci.ModeRead)
//		n, err := uci.FileRead(buf[:])
//		uci.Close()
//
//		s, err := uci.TCPConnect("example.org", 80)
//		uci.NetWrite(s, request[:])
//		n, err = uci.NetRead(s, buf[:])
//		uci.NetClose(s)
//	}
//
// Errors are bytes: 0 = ok, else the number at the start of the status
// text of the Ultimate ("82,FILE NOT FOUND" is 82, see the Err constants),
// or ErrRejected.
//
// The Ultimate speaks ASCII. Strings (names, paths, hosts) are converted
// from PETSCII: unshifted letters become small letters, shifted letters
// capitals. So with the default -charset upper all letters are sent as
// small letters, with -charset mixed as they are written in the source.
// Byte slices are sent as they are, and what the Ultimate answers is not
// converted.
//
// Every command follows the same steps, which are also public for
// commands this package has no function for: Begin, parameters with Put /
// PutUint16 / PutBytes / PutString, Push, then Read and Status (or Code)
// and Accept, which says whether another packet follows. Request does all
// of that for a command with one answer.
package uci

import "unsafe"

// The targets of commands.
const (
	DOS1    = 1 // files (the first of two independent file interfaces)
	DOS2    = 2
	Network = 3
	Control = 4
)

// Errors.
const (
	ErrUnknownCommand      = 21
	ErrFileNotFound        = 82
	ErrNoSuchDirectory     = 83
	ErrNoFileToClose       = 84
	ErrNoFileOpen          = 85
	ErrCannotReadDirectory = 86
	ErrNoInformation       = 88
	ErrProhibited          = 98
	ErrNotImplemented      = 99
	ErrRejected            = 255 // the interface did not take the command
)

// Errors of NetRead.
const (
	ErrClosed  = 1 // the other side closed the connection
	ErrNoData  = 2 // nothing has arrived yet
	chunkBytes = 512
)

// Flags of Open.
const (
	ModeRead     = 0x01
	ModeWrite    = 0x02
	CreateNew    = 0x04 // create the file; fail if it exists
	CreateAlways = 0x08 // create the file; replace it if it exists
)

// Request runs a whole command: params after the target and command
// bytes, the answer in out. Returns the length of the answer.
func Request(target, command byte, params, out []byte) (n uint16, err byte) {
	Begin(target, command)
	PutBytes(params)
	n, err = run(out)
	return
}

// ask runs a command without parameters and collects its answer.
func ask(target, command byte, out []byte) (n uint16, err byte) {
	Begin(target, command)
	n, err = run(out)
	return
}

// named runs a file command with a name.
func named(command byte, name string) byte {
	Begin(DOS1, command)
	PutString(name)
	return run0()
}

// Files and directories on the storage of the Ultimate (target DOS1).
// One file can be open at a time.

// Identify reads the name and version of the file interface
// ("ULTIMATE-II DOS V1.2").
func Identify(out []byte) (n uint16, err byte) {
	n, err = ask(DOS1, 0x01, out)
	return
}

// Open opens a file: uci.Open("/Usb0/data.bin", uci.ModeRead),
// uci.Open("new.txt", uci.ModeWrite|uci.CreateAlways).
func Open(name string, flags byte) byte {
	Begin(DOS1, 0x02)
	Put(flags)
	PutString(name)
	return run0()
}

// Close closes the open file.
func Close() byte {
	Begin(DOS1, 0x03)
	return run0()
}

// FileRead reads up to len(out) bytes from the open file and returns how
// many there were (fewer at the end of the file).
func FileRead(out []byte) (n uint16, err byte) {
	Begin(DOS1, 0x04)
	PutUint16(uint16(len(out)))
	n, err = run(out)
	return
}

// FileWrite writes data to the open file.
func FileWrite(data []byte) byte {
	// A command holds 896 bytes, four of them the header.
	for len(data) > 0 {
		n := len(data)
		if n > chunkBytes {
			n = chunkBytes
		}
		Begin(DOS1, 0x05)
		PutUint16(0)
		PutBytes(data[:n])
		if err := run0(); err != 0 {
			return err
		}
		data = data[n:]
	}
	return 0
}

// FileWriteString writes text (up to 512 characters) to the open file,
// as ASCII.
func FileWriteString(s string) byte {
	Begin(DOS1, 0x05)
	PutUint16(0)
	PutString(s)
	return run0()
}

// Seek moves to a position in the open file.
func Seek(pos uint32) byte {
	Begin(DOS1, 0x06)
	PutUint16(uint16(pos))
	PutUint16(uint16(pos >> 16))
	return run0()
}

// FileInfo reads information about the open file: size (4 bytes, low
// byte first), date and time (2 bytes each, FAT format), extension (3
// bytes), attributes (1 byte), then the name.
func FileInfo(out []byte) (n uint16, err byte) {
	n, err = ask(DOS1, 0x07, out)
	return
}

// FileSize returns the size of the open file.
func FileSize() (size uint32, err byte) {
	_, err = ask(DOS1, 0x07, unsafe.Slice((*byte)(unsafe.Pointer(&size)), 4))
	return
}

// Delete deletes a file.
func Delete(name string) byte { return named(0x09, name) }

// Cd changes the current directory.
func Cd(path string) byte { return named(0x11, path) }

// Path reads the current directory.
func Path(out []byte) (n uint16, err byte) {
	n, err = ask(DOS1, 0x12, out)
	return
}

// Mkdir creates a directory.
func Mkdir(name string) byte { return named(0x16, name) }

// OpenDir opens the current directory for ReadDir.
func OpenDir() byte {
	Begin(DOS1, 0x13)
	return run0()
}

// ReadDir starts reading the entries after OpenDir. Each packet is one
// entry, an attribute byte (bit 4: directory) and the name: read it with
// Read, go on with Accept while that returns true.
func ReadDir() byte {
	Begin(DOS1, 0x14)
	if Push() {
		return 0
	}
	return ErrRejected
}

// Mount mounts a disk image on the drive of the Ultimate with IEC number
// drive (0: the drive that was used last).
func Mount(drive byte, image string) byte {
	Begin(DOS1, 0x23)
	Put(drive)
	PutString(image)
	return run0()
}

// Unmount removes the disk from a drive.
func Unmount(drive byte) byte {
	Begin(DOS1, 0x24)
	Put(drive)
	return run0()
}

// Time reads the date and time of the clock of the Ultimate:
// "2026/11/11 12:34:56".
func Time(out []byte) (n uint16, err byte) {
	n, err = ask(DOS1, 0x26, out)
	return
}

// TCP and UDP through the network of the Ultimate (target Network).

// NetIdentify reads the name and version of the network interface.
func NetIdentify(out []byte) (n uint16, err byte) {
	n, err = ask(Network, 0x01, out)
	return
}

// Interfaces returns the number of network interfaces.
func Interfaces() (count, err byte) {
	_, err = ask(Network, 0x02, unsafe.Slice(&count, 1))
	return
}

// IPAddress reads the addresses of an interface (0 = the first) into
// out: IP address, netmask and gateway, 4 bytes each.
func IPAddress(iface byte, out []byte) (n uint16, err byte) {
	Begin(Network, 0x05)
	Put(iface)
	n, err = run(out)
	return
}

func connect(command byte, host string, port uint16) (socket, err byte) {
	Begin(Network, command)
	PutUint16(port)
	PutString(host)
	Put(0)
	_, err = run(unsafe.Slice(&socket, 1))
	return
}

// TCPConnect opens a TCP connection and returns the socket.
func TCPConnect(host string, port uint16) (socket, err byte) {
	socket, err = connect(0x07, host, port)
	return
}

// UDPConnect opens a UDP socket to a host.
func UDPConnect(host string, port uint16) (socket, err byte) {
	socket, err = connect(0x08, host, port)
	return
}

// NetClose closes a socket.
func NetClose(socket byte) byte {
	Begin(Network, 0x09)
	Put(socket)
	return run0()
}

// NetRead reads what has arrived on a socket, up to len(out) bytes (and
// at most 510 at a time), and returns how many bytes. ErrClosed: the
// other side closed the connection; ErrNoData: nothing has arrived yet.
func NetRead(socket byte, out []byte) (n uint16, err byte) {
	want := uint16(len(out))
	if want > 510 {
		want = 510
	}
	Begin(Network, 0x10)
	Put(socket)
	PutUint16(want)
	if !Push() {
		return 0, ErrRejected
	}
	// The answer starts with the number of bytes.
	Read(unsafe.Slice((*byte)(unsafe.Pointer(&n)), 2))
	if n > want {
		n = want
	}
	Read(out[:n])
	err = Code()
	for Accept() {
	}
	return
}

// NetWrite sends data on a socket and returns how many bytes were taken.
func NetWrite(socket byte, data []byte) (sent uint16, err byte) {
	for len(data) > 0 {
		n := len(data)
		if n > chunkBytes {
			n = chunkBytes
		}
		var count uint16
		Begin(Network, 0x11)
		Put(socket)
		PutBytes(data[:n])
		_, err = run(unsafe.Slice((*byte)(unsafe.Pointer(&count)), 2))
		if err != 0 {
			return
		}
		sent += count
		data = data[n:]
	}
	return
}

// The machine itself (target Control).

// ControlIdentify reads the name and version of the control interface.
func ControlIdentify(out []byte) (n uint16, err byte) {
	n, err = ask(Control, 0x01, out)
	return
}

// Hardware reads the name of the hardware ("ULTIMATE 64").
func Hardware(out []byte) (n uint16, err byte) {
	Begin(Control, 0x28)
	Put(0)
	n, err = run(out)
	return
}

// Reboot restarts the C64. Does not return if it works.
func Reboot() byte {
	Begin(Control, 0x06)
	if Push() {
		return 0
	}
	return ErrRejected
}
