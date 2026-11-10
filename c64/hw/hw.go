// Package hw maps the C64 hardware: VIC-II, SID, the two CIAs, screen and
// colour RAM and the CPU port.
//
// The variables are placed at their hardware addresses with //c64:at, so
//
//	hw.VIC.Border = hw.Red
//
// compiles to LDA #2 / STA $D020. Every access to them is a real memory
// access (they are volatile). On the host (go build without the c64 tag)
// they are ordinary variables, which keeps gopls and go vet working.
package hw

// Colours.
const (
	Black      = 0
	White      = 1
	Red        = 2
	Cyan       = 3
	Purple     = 4
	Green      = 5
	Blue       = 6
	Yellow     = 7
	Orange     = 8
	Brown      = 9
	LightRed   = 10
	DarkGrey   = 11
	Grey       = 12
	LightGreen = 13
	LightBlue  = 14
	LightGrey  = 15
)

// SpritePos is the position register pair of one sprite.
type SpritePos struct {
	X, Y byte
}

// VICRegs is the register file of the VIC-II at $D000.
type VICRegs struct {
	Sprite            [8]SpritePos // $D000-$D00F
	SpriteXMSB        byte         // $D010: bit 8 of the X positions
	Control1          byte         // $D011: YSCROLL, 25 rows, screen on, bitmap, ECM, raster bit 8
	Raster            byte         // $D012
	LightPenX         byte         // $D013
	LightPenY         byte         // $D014
	SpriteEnable      byte         // $D015
	Control2          byte         // $D016: XSCROLL, 40 columns, multicolour
	SpriteExpandY     byte         // $D017
	Memory            byte         // $D018: screen and character/bitmap base
	IRQStatus         byte         // $D019
	IRQEnable         byte         // $D01A
	SpritePriority    byte         // $D01B: 1 = behind the background
	SpriteMulticolor  byte         // $D01C
	SpriteExpandX     byte         // $D01D
	SpriteCollision   byte         // $D01E: sprite-sprite (cleared on read)
	SpriteBgCollision byte         // $D01F: sprite-background (cleared on read)
	Border            byte         // $D020
	Background        [4]byte      // $D021-$D024
	SpriteMC          [2]byte      // $D025-$D026: shared sprite multicolours
	SpriteColor       [8]byte      // $D027-$D02E
}

//c64:at $d000
var VIC VICRegs

// Voice is one SID voice.
type Voice struct {
	Freq    uint16 // $D400/$D401
	Pulse   uint16 // $D402/$D403 (12 bit)
	Control byte   // $D404: gate, sync, ring, test, waveforms
	AD      byte   // $D405: attack/decay
	SR      byte   // $D406: sustain/release
}

// SIDRegs is the register file of the SID at $D400. All registers except
// the last four are write-only: reading them returns garbage.
type SIDRegs struct {
	Voice      [3]Voice
	Cutoff     uint16 // $D415/$D416: bits 0-2 in the low byte, 3-10 in the high byte
	Resonance  byte   // $D417: resonance (high nibble) and filter routing
	ModeVolume byte   // $D418: filter mode (high nibble) and volume
	PotX       byte   // $D419
	PotY       byte   // $D41A
	Osc3       byte   // $D41B
	Env3       byte   // $D41C
}

//c64:at $d400
var SID SIDRegs

// CIARegs is the register file of a 6526 CIA.
type CIARegs struct {
	PRA     byte // port A
	PRB     byte // port B
	DDRA    byte
	DDRB    byte
	TimerA  uint16
	TimerB  uint16
	TOD10th byte
	TODSec  byte
	TODMin  byte
	TODHour byte
	SDR     byte
	ICR     byte // interrupt control
	CRA     byte
	CRB     byte
}

// CIA1 at $DC00: keyboard, joysticks, IRQ timer.
//
//c64:at $dc00
var CIA1 CIARegs

// CIA2 at $DD00: VIC bank (bits 0-1 of PRA, inverted), serial bus, NMI.
//
//c64:at $dd00
var CIA2 CIARegs

// Screen is the default text screen at $0400.
//
//c64:at $0400
var Screen [1000]byte

// SpritePointers are the sprite data pointers of the default screen.
//
//c64:at $07f8
var SpritePointers [8]byte

// ColorRAM at $D800 (low nibble only).
//
//c64:at $d800
var ColorRAM [1000]byte

// CPUPort is the 6510 port at $01 (memory configuration).
//
//c64:at $01
var CPUPort byte

// Memory configurations for CPUPort.
const (
	// AllROMs: BASIC, KERNAL and I/O visible (power-on).
	AllROMs = 0x37
	// NoBASIC: RAM at $A000-$BFFF, KERNAL and I/O visible.
	NoBASIC = 0x36
	// IOOnly: RAM everywhere except I/O at $D000.
	IOOnly = 0x35
)

// WaitRaster busy-waits until the raster beam reaches line (0-255).
func WaitRaster(line byte) {
	for VIC.Raster != line {
	}
}

// WaitFrame waits for the bottom of the visible screen (raster line 251),
// so that changes made afterwards do not tear.
func WaitFrame() {
	for VIC.Raster == 251 {
	}
	for VIC.Raster != 251 {
	}
}

// SetVICBank selects the 16K bank of the VIC-II (0: $0000, 1: $4000,
// 2: $8000, 3: $C000).
func SetVICBank(bank byte) {
	CIA2.DDRA |= 3
	CIA2.PRA = CIA2.PRA&0xfc | (3 - bank&3)
}

// SetScreen sets the screen (0-15, in units of 1K) and character set or
// bitmap base (0-7, in units of 2K) inside the VIC bank.
func SetScreen(screen, charset byte) {
	VIC.Memory = screen<<4 | charset<<1
}

// BankOutBASIC makes $A000-$BFFF RAM.
func BankOutBASIC() { CPUPort = NoBASIC }
