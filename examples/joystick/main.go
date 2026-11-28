// Joystick in port 2 moves a ball (fire turns it red), pressed keys are
// shown, RUN/STOP returns to BASIC.
package main

import (
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/input"
	"github.com/guidobonerz/c64_go/c64/kernal"
	"github.com/guidobonerz/c64_go/c64/text"
)

const (
	ball = 81 // screen code of the filled circle
	top  = 5
)

func main() {
	text.Clear()
	println("JOYSTICK 2 MOVES THE BALL, KEYS ARE")
	println("SHOWN, RUN/STOP ENDS.")
	text.PutString(0, 3, "KEY:", hw.LightBlue)
	x, y := byte(20), byte(14)
	frame := byte(0)
	for {
		hw.WaitFrame()
		if kernal.Stop() {
			break
		}
		if k := input.Key(); k != 0 {
			text.PutChar(5, 3, text.ScreenCode(k), hw.Yellow)
		}
		j := input.Joy(2)
		frame++
		if frame&3 == 0 {
			text.PutChar(x, y, ' ', hw.White)
			if j&input.Up != 0 && y > top {
				y--
			}
			if j&input.Down != 0 && y < text.Height-1 {
				y++
			}
			if j&input.Left != 0 && x > 0 {
				x--
			}
			if j&input.Right != 0 && x < text.Width-1 {
				x++
			}
		}
		color := byte(hw.White)
		if j&input.Fire != 0 {
			color = hw.Red
		}
		text.PutChar(x, y, ball, color)
	}
	text.Clear()
}
