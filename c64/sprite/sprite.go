// Package sprite controls the eight hardware sprites.
//
// Sprite images are 63 bytes (24x21 pixels, or 12x21 in multicolour) at a
// 64-byte block inside the VIC bank; image n is at address n*64 in bank 0.
// Load copies image data there, SetImage points a sprite at it.
package sprite

import (
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/mem"
)

var bit = [8]byte{1, 2, 4, 8, 16, 32, 64, 128}

// PointerAddr is the address of the sprite pointers: screen + $3F8.
var PointerAddr uintptr = 0x07f8

// Load copies a sprite image (up to 64 bytes) to block (address block*64
// in the VIC bank 0).
func Load(block byte, data []byte) {
	dst := mem.Bytes(uintptr(block)*64, 64)
	copy(dst, data)
}

// SetImage selects the image block of sprite n.
func SetImage(n, block byte) { mem.Poke(PointerAddr+uintptr(n), block) }

// Show enables sprite n.
func Show(n byte) { hw.VIC.SpriteEnable |= bit[n] }

// Hide disables sprite n.
func Hide(n byte) { hw.VIC.SpriteEnable &^= bit[n] }

// HideAll disables all sprites.
func HideAll() { hw.VIC.SpriteEnable = 0 }

// Move places sprite n at x (0-511) and y (0-255). The visible screen
// starts at x=24, y=50.
func Move(n byte, x uint16, y byte) {
	hw.VIC.Sprite[n].X = byte(x)
	hw.VIC.Sprite[n].Y = y
	if x > 255 {
		hw.VIC.SpriteXMSB |= bit[n]
	} else {
		hw.VIC.SpriteXMSB &^= bit[n]
	}
}

// X returns the x position of sprite n.
func X(n byte) uint16 {
	x := uint16(hw.VIC.Sprite[n].X)
	if hw.VIC.SpriteXMSB&bit[n] != 0 {
		x += 256
	}
	return x
}

// Y returns the y position of sprite n.
func Y(n byte) byte { return hw.VIC.Sprite[n].Y }

// SetColor sets the colour of sprite n.
func SetColor(n, color byte) { hw.VIC.SpriteColor[n] = color }

// SetMulticolor switches sprite n between hires and multicolour.
func SetMulticolor(n byte, on bool) {
	if on {
		hw.VIC.SpriteMulticolor |= bit[n]
	} else {
		hw.VIC.SpriteMulticolor &^= bit[n]
	}
}

// SharedColors sets the two colours all multicolour sprites share.
func SharedColors(c1, c2 byte) {
	hw.VIC.SpriteMC[0] = c1
	hw.VIC.SpriteMC[1] = c2
}

// Expand doubles sprite n in width and/or height.
func Expand(n byte, x, y bool) {
	if x {
		hw.VIC.SpriteExpandX |= bit[n]
	} else {
		hw.VIC.SpriteExpandX &^= bit[n]
	}
	if y {
		hw.VIC.SpriteExpandY |= bit[n]
	} else {
		hw.VIC.SpriteExpandY &^= bit[n]
	}
}

// Behind puts sprite n behind (true) or in front of the background.
func Behind(n byte, on bool) {
	if on {
		hw.VIC.SpritePriority |= bit[n]
	} else {
		hw.VIC.SpritePriority &^= bit[n]
	}
}

// Collisions returns (and clears) the sprite-sprite collision bits.
func Collisions() byte { return hw.VIC.SpriteCollision }

// BgCollisions returns (and clears) the sprite-background collision bits.
func BgCollisions() byte { return hw.VIC.SpriteBgCollision }

// Hit reports whether sprite n is set in a collision mask.
func Hit(mask, n byte) bool { return mask&bit[n] != 0 }
