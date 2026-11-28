//go:build !c64

package sprite

import (
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/mem"
)

func Move(n byte, x uint16, y byte) {
	hw.VIC.Sprite[n].X = byte(x)
	hw.VIC.Sprite[n].Y = y
	if x > 255 {
		hw.VIC.SpriteXMSB |= bit[n]
	} else {
		hw.VIC.SpriteXMSB &^= bit[n]
	}
}

func X(n byte) uint16 {
	x := uint16(hw.VIC.Sprite[n].X)
	if hw.VIC.SpriteXMSB&bit[n] != 0 {
		x += 256
	}
	return x
}

func flag(reg, n byte, on bool) {
	a := 0xd000 + uintptr(reg)
	if on {
		mem.Poke(a, mem.Peek(a)|bit[n&7])
	} else {
		mem.Poke(a, mem.Peek(a)&^bit[n&7])
	}
}
