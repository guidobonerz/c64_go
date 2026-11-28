// UI: boxes drawn with the PETSCII line characters: square and round
// corners, with titles, and a panel on top of the others.
package main

import (
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/text"
	"github.com/guidobonerz/c64_go/c64/ui"
)

func main() {
	text.Colors(hw.Black, hw.Black)
	text.Fill(0x20, hw.LightGrey)

	ui.TitledFrame(0, 0, 40, 25, ui.Round, hw.Blue, " C64-UI ")

	ui.Frame(2, 2, 17, 7, ui.Square, hw.White)
	text.PutString(4, 4, "SQUARE", hw.LightGrey)

	ui.Frame(21, 2, 17, 7, ui.Round, hw.Yellow)
	text.PutString(23, 4, "ROUND", hw.LightGrey)

	ui.TitledFrame(2, 10, 17, 7, ui.Square, hw.Cyan, " FILES ")
	text.PutString(4, 12, "HELLO.PRG", hw.LightGrey)
	text.PutString(4, 13, "NOTES.SEQ", hw.LightGrey)

	ui.TitledFrame(21, 10, 17, 7, ui.Round, hw.Green, " STATUS ")
	text.PutString(23, 12, "ALL IS WELL", hw.LightGrey)

	// A panel clears what is under it.
	ui.TitledPanel(11, 15, 18, 6, ui.Round, hw.LightRed, " QUIT? ")
	text.PutString(14, 17, "YES     NO", hw.White)

	for {
	}
}
