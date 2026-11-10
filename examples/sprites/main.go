// Sprites: move a ball with the joystick in port 2; a raster interrupt
// paints a colour band behind the score line. Fire changes the colour.
package main

import (
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/input"
	"github.com/guidobonerz/c64_go/c64/irq"
	"github.com/guidobonerz/c64_go/c64/sprite"
	"github.com/guidobonerz/c64_go/c64/text"
)

// A 24x21 ball, 3 bytes per line.
var ball = [63]byte{
	0x00, 0x7e, 0x00,
	0x03, 0xff, 0xc0,
	0x07, 0xff, 0xe0,
	0x1f, 0xff, 0xf8,
	0x1f, 0xff, 0xf8,
	0x3f, 0xff, 0xfc,
	0x7f, 0xff, 0xfe,
	0x7f, 0xff, 0xfe,
	0xff, 0xff, 0xff,
	0xff, 0xff, 0xff,
	0xff, 0xff, 0xff,
	0xff, 0xff, 0xff,
	0xff, 0xff, 0xff,
	0x7f, 0xff, 0xfe,
	0x7f, 0xff, 0xfe,
	0x3f, 0xff, 0xfc,
	0x1f, 0xff, 0xf8,
	0x1f, 0xff, 0xf8,
	0x07, 0xff, 0xe0,
	0x03, 0xff, 0xc0,
	0x00, 0x7e, 0x00,
}

func bandOn()  { hw.VIC.Background[0] = hw.Blue }
func bandOff() { hw.VIC.Background[0] = hw.Black }

func main() {
	text.Colors(hw.Black, hw.Black)
	text.Clear()
	text.PutString(11, 1, "GO64 SPRITE DEMO", hw.White)
	text.PutString(8, 23, "JOYSTICK 2 - FIRE: COLOUR", hw.Grey)

	sprite.Load(13, ball[:])
	sprite.SetImage(0, 13)
	sprite.SetColor(0, hw.Yellow)
	sprite.Show(0)

	irq.Add(50, bandOn)
	irq.Add(66, bandOff)

	x, y := uint16(160), byte(140)
	color := byte(hw.Yellow)
	fireHeld := false
	for {
		hw.WaitFrame()
		j := input.Joy(2)
		if j&input.Left != 0 && x > 24 {
			x -= 2
		}
		if j&input.Right != 0 && x < 320 {
			x += 2
		}
		if j&input.Up != 0 && y > 50 {
			y -= 2
		}
		if j&input.Down != 0 && y < 229 {
			y += 2
		}
		fire := j&input.Fire != 0
		if fire && !fireHeld {
			color = (color + 1) & 15
			if color == hw.Black {
				color = hw.White
			}
			sprite.SetColor(0, color)
		}
		fireHeld = fire
		sprite.Move(0, x, y)
	}
}
