// WiC64: shows the state of the WiFi module on the user port and fetches
// a text from the web.
//
// In mimic: mimic --machine c64 --option userport=wic64
// (with --net off the module is there, but has no connection).
package main

import (
	"github.com/guidobonerz/c64_go/c64/kernal"
	"github.com/guidobonerz/c64_go/c64/text"
	"github.com/guidobonerz/c64_go/c64/wic64"
)

// The page to fetch: plain text.
const url = "http://example.org/"

var buf [64]byte

// show prints text from the WiC64 or the web (ASCII; other bytes are
// left out).
func show(b []byte) {
	for _, c := range b {
		if c == '\n' {
			kernal.Chrout(kernal.Return)
		}
		if c >= 0x20 && c <= 0x7e {
			if c >= 'a' && c <= 'z' {
				c -= 0x20
			}
			kernal.Chrout(c)
		}
	}
}

// line prints a label and the text in buf, or the error.
func line(label string, n uint16, err byte) {
	text.Print(label)
	if err == 0 {
		show(buf[:n])
	} else {
		text.Print("ERROR ")
		text.PrintUint(uint16(err))
	}
	text.Println("")
}

func main() {
	if !wic64.Present() {
		text.Println("NO WIC64 ON THE USER PORT.")
		return
	}
	n, err := wic64.Version(buf[:])
	line("WIC64 FIRMWARE ", n, err)

	if !wic64.IsConnected() {
		text.Println("NOT CONNECTED TO A WIFI NETWORK.")
		n, err = wic64.StatusMessage(buf[:])
		line("STATUS: ", n, err)
		return
	}
	n, err = wic64.SSID(buf[:])
	line("NETWORK: ", n, err)
	n, err = wic64.IP(buf[:])
	line("ADDRESS: ", n, err)
	n, err = wic64.LocalTime(buf[:])
	line("TIME:    ", n, err)

	// A page can be larger than any buffer here: ask for it, then read
	// and print it piece by piece. This shows the first 400 bytes.
	text.Println("")
	text.Print(url)
	text.Println(":")
	size, err := wic64.RequestString(wic64.CmdHTTPGet, url)
	if err != 0 {
		text.Print("ERROR ")
		text.PrintUint(uint16(err))
		text.Println("")
		n, err = wic64.StatusMessage(buf[:])
		line("", n, err)
		return
	}
	for shown := uint16(0); shown < 400; shown += n {
		n = wic64.Read(buf[:])
		if n == 0 {
			break
		}
		show(buf[:n])
	}
	text.Println("")
	text.Print("(")
	text.PrintUint(size)
	text.Println(" BYTES)")
}
