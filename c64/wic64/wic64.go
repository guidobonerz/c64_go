// Package wic64 talks to the WiC64, a WiFi module for the user port: HTTP
// requests, a TCP connection and information about the network.
//
//	if wic64.Present() {
//		n, err := wic64.HTTPGet("http://example.org/hello.txt", buf[:])
//		...
//	}
//
// Every exchange is a request and a response: a command byte with a
// payload goes out, a status and data come back. Command does one
// exchange; the functions for the usual commands are built on it. For a
// response that is larger than your buffer, use Request and then Read
// piece by piece (Remaining says how much is left).
//
// Errors are bytes: 0 = ok, else the status of the WiC64 (see the Err
// constants), or ErrNoDevice.
//
// The WiC64 speaks ASCII. Strings (URLs, hosts) are converted from
// PETSCII: unshifted letters become small letters, shifted letters
// capitals. So with the default -charset upper all letters are sent as
// small letters, with -charset mixed as they are written in the source.
// Byte slices are sent as they are, and what comes back is not converted.
package wic64

import "unsafe"

// Errors.
const (
	ErrInternal   = 1   // the WiC64 could not do it (see StatusMessage)
	ErrClient     = 2   // the request was wrong: unknown command, bad URL, ...
	ErrConnection = 3   // no WiFi connection
	ErrNetwork    = 4   // the network or the remote host did not answer in time
	ErrServer     = 5   // the server answered with an error (HTTP status outside 200-299)
	ErrNoDevice   = 255 // no WiC64 answered
)

// The command bytes (Command, Request).
const (
	CmdVersion        = 0x00
	CmdHTTPGet        = 0x01
	CmdIP             = 0x06
	CmdSetServer      = 0x08
	CmdSSID           = 0x10
	CmdRSSI           = 0x11
	CmdServer         = 0x12
	CmdMAC            = 0x14
	CmdLocalTime      = 0x15
	CmdTCPOpen        = 0x21
	CmdTCPRead        = 0x22
	CmdTCPWrite       = 0x23
	CmdVersionNumbers = 0x26
	CmdPostURL        = 0x28
	CmdStatusMessage  = 0x2a
	CmdPostData       = 0x2b
	CmdIsConnected    = 0x2c
	CmdTCPClose       = 0x2e
	CmdTCPAvailable   = 0x30
	CmdRemoteTimeout  = 0x32
	CmdEcho           = 0xfe
)

var (
	// wait is how long a response may take, in units of 0.85 seconds.
	wait byte = 12
	// left counts the bytes of the response that have not been read.
	left uint16
)

// SetWait sets how long this package waits for a response, in seconds
// (the default is about 10). The WiC64 itself gives up on a server after
// 5 seconds; see SetRemoteTimeout.
func SetWait(seconds byte) {
	// 0.85 s per unit: seconds * 1.17, at least one.
	units := seconds>>3 + 1
	if units > 255-seconds {
		wait = 255
		return
	}
	wait = seconds + units
}

// Request sends a request and receives the status of the response. It
// returns the length of the response data, which Read then delivers.
func Request(command byte, payload []byte) (n uint16, err byte) {
	err = request(command, payload)
	return left, err
}

// RequestString is Request with text as the payload, sent as ASCII.
func RequestString(command byte, s string) (n uint16, err byte) {
	err = requestString(command, s)
	return left, err
}

// Remaining returns the bytes of the response that have not been read.
// The next request drops them.
func Remaining() uint16 { return left }

// Command is one exchange: it sends command with payload and reads the
// response into out (what does not fit is dropped). Returns the number
// of bytes.
func Command(command byte, payload, out []byte) (n uint16, err byte) {
	err = request(command, payload)
	if err == 0 {
		n = Read(out)
	}
	return
}

// stringCommand is Command with text as the payload.
func stringCommand(command byte, s string, out []byte) (n uint16, err byte) {
	err = requestString(command, s)
	if err == 0 {
		n = Read(out)
	}
	return
}

// text is Command without a payload, for responses that are text ending
// with a zero byte: the length is that of the text.
func text(command byte, out []byte) (n uint16, err byte) {
	err = request(command, nil)
	if err == 0 {
		n = readText(out)
	}
	return
}

// Present reports whether a WiC64 answers. Waits about a second if there
// is none.
func Present() bool {
	w := wait
	wait = 1
	err := request(CmdVersion, nil)
	wait = w
	return err == 0
}

// Version reads the firmware version as text ("2.1.0").
func Version(out []byte) (n uint16, err byte) {
	n, err = text(CmdVersion, out)
	return
}

// IsConnected reports whether the WiC64 is connected to a WiFi network.
func IsConnected() bool { return request(CmdIsConnected, nil) == 0 }

// IP reads the IP address as text ("192.168.1.23").
func IP(out []byte) (n uint16, err byte) {
	n, err = text(CmdIP, out)
	return
}

// MAC reads the MAC address as text.
func MAC(out []byte) (n uint16, err byte) {
	n, err = text(CmdMAC, out)
	return
}

// SSID reads the name of the WiFi network.
func SSID(out []byte) (n uint16, err byte) {
	n, err = text(CmdSSID, out)
	return
}

// RSSI reads the signal strength as text ("-61dBm").
func RSSI(out []byte) (n uint16, err byte) {
	n, err = text(CmdRSSI, out)
	return
}

// LocalTime reads the local time as text: "HH:MM:SS DD-MM-YYYY".
func LocalTime(out []byte) (n uint16, err byte) {
	n, err = text(CmdLocalTime, out)
	return
}

// StatusMessage reads the text of the last error (up to 40 bytes).
func StatusMessage(out []byte) (n uint16, err byte) {
	one := byte(1)
	err = request(CmdStatusMessage, unsafe.Slice(&one, 1))
	if err == 0 {
		n = readText(out)
	}
	return
}

// SetRemoteTimeout sets how long the WiC64 waits for a server, in
// seconds, for the next request (then it is 5 seconds again).
func SetRemoteTimeout(seconds byte) byte {
	return request(CmdRemoteTimeout, unsafe.Slice(&seconds, 1))
}

// Server reads the default server: a URL that starts with "!" is
// relative to it.
func Server(out []byte) (n uint16, err byte) {
	n, err = text(CmdServer, out)
	return
}

// SetServer sets the default server ("http://example.org/c64/").
func SetServer(url string) byte { return requestString(CmdSetServer, url) }

// HTTPGet fetches a URL (http://) and reads the body into out. It
// returns the number of bytes read; if the body is larger, use
// RequestString(CmdHTTPGet, url) and Read it in pieces.
func HTTPGet(url string, out []byte) (n uint16, err byte) {
	n, err = stringCommand(CmdHTTPGet, url, out)
	return
}

// HTTPPost posts data to a URL and reads the answer into out.
func HTTPPost(url string, data, out []byte) (n uint16, err byte) {
	err = requestString(CmdPostURL, url)
	if err == 0 {
		n, err = Command(CmdPostData, data, out)
	}
	return
}

// TCPOpen opens the TCP connection (there is one at a time):
// "example.org:80".
func TCPOpen(hostAndPort string) byte { return requestString(CmdTCPOpen, hostAndPort) }

// TCPAvailable returns the number of bytes that have arrived on the TCP
// connection.
func TCPAvailable() (n uint16, err byte) {
	_, err = Command(CmdTCPAvailable, nil, unsafe.Slice((*byte)(unsafe.Pointer(&n)), 2))
	return
}

// TCPRead reads what has arrived on the TCP connection. ErrNetwork: the
// connection is closed.
func TCPRead(out []byte) (n uint16, err byte) {
	n, err = Command(CmdTCPRead, nil, out)
	return
}

// TCPWrite sends data on the TCP connection.
func TCPWrite(data []byte) byte { return request(CmdTCPWrite, data) }

// TCPWriteString sends text on the TCP connection, as ASCII. (A "\n" in
// the source is sent as a carriage return, 13.)
func TCPWriteString(s string) byte { return requestString(CmdTCPWrite, s) }

// TCPClose closes the TCP connection.
func TCPClose() byte { return request(CmdTCPClose, nil) }

// Echo sends data and gets it back: a test of the connection to the
// WiC64.
func Echo(data, out []byte) (n uint16, err byte) {
	n, err = Command(CmdEcho, data, out)
	return
}
