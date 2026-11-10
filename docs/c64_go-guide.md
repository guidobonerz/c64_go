# c64_go User Guide

c64_go compiles Go programs for the Commodore 64. You write ordinary Go,
with ordinary tooling (gopls, `go vet`, your editor), and c64_go turns it
into a program file that the C64 loads and runs. The compiler is written
in Rust and has no dependencies; it hands the generated 6510 assembly to
[rat](../../rat), which builds the `.prg` or `.d64`.

```go
package main

import "github.com/guidobonerz/c64_go/c64/hw"

func main() {
	println("hello from c64_go")
	hw.VIC.Border = hw.Green
}
```

```
$ c64_go build -o hello.prg .
wrote hello.prg
```

This guide explains how to install c64_go, which part of Go it supports,
how the generated program uses the machine, and how to use the C64
library for text, sprites, graphics, sound, interrupts and disk access.

**Contents**

1. [Installation](#1-installation)
2. [Your first program](#2-your-first-program)
3. [The c64_go command](#3-the-c64_go-command)
4. [The Go subset](#4-the-go-subset)
5. [Memory and the runtime](#5-memory-and-the-runtime)
6. [Directives](#6-directives)
7. [Assembly functions](#7-assembly-functions)
8. [Library reference](#8-library-reference)
9. [Cookbook](#9-cookbook)
10. [Inside the compiler](#10-inside-the-compiler)
11. [Testing](#11-testing)
12. [Troubleshooting](#12-troubleshooting)
13. [Limitations and roadmap](#13-limitations-and-roadmap)

---

## 1. Installation

| Tool | Purpose | Where c64_go looks |
|---|---|---|
| Rust (cargo) | builds c64_go | |
| **rat** | assembles the generated code | `-rat`, `C64GO_RAT`, `PATH` |
| **mimic** (optional) | runs the program (`c64_go run`, tests) | `-mimic`, `C64GO_MIMIC`, `PATH` |
| Go (optional) | gopls and `go vet` for your program; not needed to compile | |

Install the compiler from the repository:

```
cd c64_go
cargo install --path .
```

The C64 library (`c64/...`, written in Go and assembly) is embedded in the
`c64_go` binary, so the binary works on its own. To work on the library
itself, point c64_go at a checkout:

```
set C64GO_ROOT=C:\Users\me\git\c64_go        (Windows)
export C64GO_ROOT=$HOME/git/c64_go            (Linux, macOS)
```

### A project

A c64_go program is a normal Go module that requires the library:

```
mygame/
  go.mod
  main.go
  sprites.bin
```

```
module mygame

go 1.22

require github.com/guidobonerz/c64_go v0.0.0

// while the library is not published:
replace github.com/guidobonerz/c64_go => ../c64_go
```

c64_go itself only reads the `module` line. The `require` and `replace`
lines are for gopls and `go vet`, which then find the library and give you
completion and type checking for the C64 packages.

---

## 2. Your first program

```go
package main

import (
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/text"
)

func fib(n byte) uint16 {
	a, b := uint16(0), uint16(1)
	for i := byte(0); i < n; i++ {
		a, b = b, a+b
	}
	return a
}

func main() {
	text.Colors(hw.Black, hw.Blue)
	text.Clear()
	text.Println("FIBONACCI")
	for i := byte(0); i < 15; i++ {
		text.PrintUint(fib(i))
		text.Print(" ")
	}
	hw.VIC.Border = hw.Green
}
```

Build and run it:

```
c64_go build -o fib.prg .
c64_go run .                    # build, then start mimic with the program
```

In a real C64 or another emulator, load it with `LOAD"FIB",8,1` and `RUN`.
The program starts with a BASIC line `10 SYS 2061`. When `main` returns,
the program goes back to BASIC with `READY.`.

---

## 3. The c64_go command

```
c64_go build [flags] [dir]   compile the main package in dir (default .)
c64_go run   [flags] [dir]   build, then start it in mimic
c64_go asm   [flags] [dir]   print the generated rat assembly
```

| Flag | Meaning |
|---|---|
| `-o file` | output file: `.prg` (default) or `.d64` (a disk image with the program) |
| `-asm file` | also write the generated assembly |
| `-charset upper\|mixed` | how string literals become PETSCII (see [Strings](#strings-and-petscii)) |
| `-rat path` | the rat executable |
| `-mimic path` | the mimic executable for `c64_go run` |

Examples:

```
c64_go build -o game.d64 .              # D64 image, autostart with --disk in mimic
c64_go build -asm game.rat -o game.prg  # keep the assembly next to the program
c64_go asm . | less                     # read the generated code
```

Errors point at the Go source:

```
c64_go: main.go:12:20: append needs a heap; not supported (use arrays or slices of fixed capacity)
c64_go: recursion is not supported (static frames): main.walk -> main.walk
```

---

## 4. The Go subset

c64_go has its own type checker that follows the Go specification for the
supported subset: the same syntax, the same typing rules for untyped
constants, assignability and conversions, the same error messages where it
can. The difference is in what the C64 can run without a heap, a garbage
collector or a scheduler.

### What works

* Packages, imports of your own packages and of the `c64/...` library.
* Constants (typed and untyped, exact arithmetic), `iota`, variables,
  multiple assignment, all integer operators.
* Integer types `int8`, `uint8`/`byte`, `int16`, `uint16`, `int`, `uint`,
  `uintptr`, `int32`, `uint32`, `rune`, and `bool`.
* Arrays, structs (with one level of embedded fields), pointers, slices of
  arrays, strings.
* Functions with several results, named results, methods on value and
  pointer receivers.
* `if`, `for` (all forms, including `range` over arrays, slices, strings
  and integers), `switch` with `fallthrough`, `break` and `continue` with
  labels.
* Generic functions with explicit or inferred type arguments,
  instantiated at compile time.
* Builtins `len`, `cap`, `copy`, `clear`, `min`, `max`, `print`, `println`,
  `panic`, `new`, `make` (constant size), and `unsafe.Pointer`,
  `unsafe.Sizeof`, `unsafe.Offsetof`, `unsafe.Slice`, `unsafe.String`,
  `unsafe.Add`, `unsafe.StringData`, `unsafe.SliceData`.
* Function values of type `func()`, for interrupt handlers.

```go
package main

type Point struct{ X, Y int16 }

func (p *Point) Move(dx, dy int16) { p.X += dx; p.Y += dy }

func Max[T int16 | uint16 | byte](a, b T) T {
	if a > b {
		return a
	}
	return b
}

func divmod(a, b uint16) (uint16, uint16) { return a / b, a % b }

var table = [4]uint16{1, 10, 100, 1000}

func main() {
	p := Point{10, 20}
	p.Move(-3, 5)
	q, r := divmod(1234, 100)
	println(p.X, p.Y, q, r, Max[int16](-1, 7), Max(byte(3), 9), table[2])
	for i, c := range "GO64" {
		print(i, ":", c, " ")
	}
	println()
}
```

### Sizes

| Type | Size | Note |
|---|---|---|
| `bool`, `int8`, `uint8`, `byte` | 1 | |
| `int16`, `uint16`, **`int`**, **`uint`**, `uintptr` | 2 | `int` is 16 bit: `const X = 70000` used as `int` is a compile error |
| pointers, `func()` | 2 | |
| `int32`, `uint32`, `rune` | 4 | multiply and divide through the runtime |
| `int64`, `uint64` | 8 | add, subtract, logic, compare only |
| `string` | 4 | pointer, length |
| `[]T` | 6 | pointer, length, capacity |
| arrays, structs | sum of the elements | no padding |

Prefer `byte` and `uint16` over `int`: 8-bit arithmetic is several times
faster on the 6510.

### What does not work

These are compile errors with a message that says so:

| Feature | Why |
|---|---|
| `append`, string concatenation `s + t` (except constants), `[]byte(s)` | need a heap |
| `make` with a size that is not constant | needs a heap |
| maps | need a heap |
| interfaces, type switches, type assertions | not implemented yet |
| function literals (closures) | not implemented yet |
| generic types (`type Stack[T any]`) | not implemented yet; generic functions work |
| goroutines, channels, `select`, `defer`, `recover`, `goto` | no scheduler / not implemented |
| `float32`, `float64`, `complex` | no floating point |
| recursion | frames are static (see [Memory](#static-frames)) |
| variadic functions (other than `print`/`println`/`min`/`max`) | not implemented |
| standard library packages | only `unsafe` and the `c64/...` library |

### Different from standard Go

* **One buffer per allocation.** `new(T)`, `&T{...}`, `make([]T, 10)` and
  slice literals each get one static buffer per place in the program. It
  is cleared every time that code runs. Calling a function that returns
  such a pointer twice gives the same buffer both times.
* **`string(b)` shares memory.** Converting a `[]byte` to a `string` does
  not copy. If you change the bytes later, the string changes too.
* **No bounds or nil checks.** An index out of range reads or writes the
  wrong memory instead of panicking.
* **Division by zero** gives a wrong result instead of a panic.
* **`panic`** prints `PANIC:` and the message (for string messages), sets
  the border red and returns to BASIC.
* **`len` of a string** counts PETSCII characters: `len("£")` is 1.
* **Unused variables and imports** are not errors.

### Strings and PETSCII

String literals are converted to PETSCII when the program is compiled:

| Source | `-charset upper` (default) | `-charset mixed` |
|---|---|---|
| `"hello"` | `HELLO` (upper case letters) | `hello` (lower case) |
| `"Hello"` | `HELLO` | `Hello` |
| `"\n"` | 13 (RETURN) | 13 |
| `"£"`, `"↑"`, `"←"`, `"π"` | the PETSCII characters | |
| `"\x93"` | byte $93 (clear screen) | |

Use `-charset mixed` together with `text.Lowercase()` for mixed-case text.

Rune and byte literals like `'A'` are **not** converted: `'A'` is 65, which
is the PETSCII `A` in both character sets, but `'a'` (97) is a graphics
character. Compare with upper-case letters or use strings.

---

## 5. Memory and the runtime

### Memory map

| Address | Contents |
|---|---|
| `$0002-$0015` | runtime registers (`rt_a`, `rt_b`, `rt_r`, `rt_n`, `rt_t`, `rt_jvec`) |
| `$0016-$008F` | variables marked `//c64:zp` |
| `$00FB-$00FE` | pointer registers `zp_ptr0`, `zp_ptr1` |
| `$0801` | BASIC line `10 SYS 2061` |
| `$080D` | runtime (about 800 bytes), your code, constant data |
| after the data | **BSS**: function frames, static buffers (not stored in the file) |
| `$4000-$7FFF` | VIC bank 1, used by `c64/gfx` (matrix `$4000`, bitmap `$6000`) |
| `$A000-$FFFF` | BASIC ROM, I/O, KERNAL ROM |

The assembler stops with an error if the program and its BSS do not fit
below `$A000`, or overlap a `//c64:at` variable or embedded data placed in
that range (for example the `gfx` bitmap at `$4000`):

```
error: assert failed: c64_go: program overlaps matrix at $4000
```

### Start and exit

At start the runtime saves `$02-$8F` (the BASIC zero page), the IRQ
vector, the CPU port `$01` and the VIC registers it may change. Then it
runs the package initializers (in import order) and `main`. When `main`
returns, or when you call `sys.Exit()`, it restores everything and returns
to BASIC.

Package variables whose initializers are constant (numbers, strings,
composite literals of constants, addresses of other variables) are not
initialized by code: they are stored in the program file with their
values. `var notes = [96]uint16{...}` costs 192 bytes of data and no code.

### Static frames

The 6502 has a 256-byte stack, which is too small for Go's local
variables. c64_go gives every function a **frame at a fixed address**
instead. The frame holds the function's parameters, its results, its
local variables and its temporary values. A call copies the arguments
into the callee's frame, jumps to it with `JSR`, and copies the results
back.

Two rules follow:

1. **No recursion.** A function that calls itself, directly or through
   others, would overwrite its own frame. c64_go refuses to compile it.
2. **No sharing between main code and interrupts.** If a function runs in
   the main program and is interrupted by an IRQ handler that calls the
   same function, the handler overwrites the frame. c64_go warns when a
   function used as a value (an interrupt handler) calls functions that
   the main program also calls:

```
warning: main__onRaster is used as a function value and shares
sprite__Move with the main program; if it runs in an interrupt, the
static frames of these functions can be overwritten
```

Assembly functions have no frame and are safe to call from both.

---

## 6. Directives

Directives are comments directly above a variable. The normal Go compiler
ignores them, so the code still builds on the host.

### `//c64:at` — fixed address

```go
//c64:at $d020
var Border byte

//c64:at $0400
var Screen [1000]byte
```

The variable is not allocated: its label is the address. Every read and
write is a real memory access in program order, so hardware registers
behave as expected. `hw.VIC`, `hw.SID`, `hw.CIA1` and `hw.CIA2` are
structs placed this way.

### `//c64:zp` — zero page

```go
//c64:zp
var frame byte

//c64:zp
var ptr *byte
```

Zero-page variables are faster and smaller to access. There are 122 bytes
(`$16-$8F`).

### `//go:embed` — include a file

```go
import _ "embed"

//go:embed title.txt
var title string

//go:embed ship.spr
var shipData []byte
```

Only `string` and `[]byte` variables with exactly one file are supported.
Combined with `//c64:at`, the **contents** are placed at that address,
which is what sprite data, character sets and pictures need:

```go
//c64:at $3000
//go:embed font.bin
var font []byte          // 2 KB character set at $3000

//c64:at $2000
//go:embed sprites.bin
var sprites []byte       // sprite blocks 128... at $2000
```

`//c64:align 64` aligns embedded data or a variable without a fixed
address.

### `//c64:sid` — a SID tune

```go
//c64:sid music.sid
var music sound.Tune
```

The compiler reads the PSID header, places the tune at its load address
and fills `Init`, `Play`, `Songs` and `StartSong`. See
[Playing a SID tune](#playing-a-sid-tune).

---

## 7. Assembly functions

A function declared without a body is implemented in a `.rat` file in the
same package directory. Keep the declaration in a file with the `c64`
build tag, and a Go version for the host in a file with `!c64`, so that
`go build`, gopls and tests still work:

```go
// fast_c64.go
//go:build c64

package fast

// Swap returns the two nibbles of v swapped.
func Swap(v byte) byte
```

```go
// fast_host.go
//go:build !c64

package fast

func Swap(v byte) byte { return v<<4 | v>>4 }
```

```
; fast.rat
fast__Swap:
        asl a
        adc #$80
        rol a
        asl a
        adc #$80
        rol a
        rts
```

c64_go reads the files whose `//go:build` line is true for the tags `c64`
and `c64_go`, so `fast_c64.go` is used and `fast_host.go` is not.

### Calling convention

| | |
|---|---|
| Label | `pkg__Name`, methods `pkg__Type__Method` (`pkg` is the package name) |
| Arguments | the argument bytes in order (low byte first). Up to 3 bytes: in **A, X, Y**. More: all bytes in the memory block `pkg__Name__args` |
| Results | up to 3 bytes in **A, X, Y**; more in `pkg__Name__res` |
| Free registers | A, X, Y, flags, `rt_a`, `rt_b`, `rt_r`, `rt_n`, `rt_t`, `zp_ptr0`, `zp_ptr1` |
| Must keep | the stack pointer and all other memory |

Examples from the library:

```
; func Plot(row, col byte)       A = row, X = col
kernal__Plot:
        pha
        txa
        tay
        pla
        tax
        clc
        jmp $fff0

; func Setnam(name string)        4 bytes: kernal__Setnam__args = ptr lo, ptr hi, len lo, len hi
kernal__Setnam:
        lda kernal__Setnam__args+2
        ldx kernal__Setnam__args
        ldy kernal__Setnam__args+1
        jmp $ffbd

; func Load(verify byte, addr uint16) (err byte, end uint16)
kernal__Load:
        jsr $ffd5
        bcs @err
        lda #0
@err:   rts
```

If the routine is already in ROM with the right registers, an equate is
enough: `kernal__Chrout = $ffd2`.

The assembly can use the Go variables of its package by label
(`irq__handlers`, `irq__count`, ...) and the runtime routines
(`rt_memcpy`, `rt_mul16`, ...). A package's `.rat` files are included
when any of its functions is used.

---

## 8. Library reference

Import path prefix: `github.com/guidobonerz/c64_go/`.

### c64/hw — hardware registers

```go
hw.VIC.Border = hw.Black
hw.VIC.Background[0] = hw.Blue
hw.VIC.Sprite[0].X = 100
hw.VIC.SpriteEnable |= 1
hw.SID.Voice[0].Freq = 7493
hw.SID.ModeVolume = 15
hw.Screen[0] = 1                    // "A" in the top left corner
hw.ColorRAM[0] = hw.White
if hw.CIA1.PRA&16 == 0 { /* fire on joystick 2 */ }
```

| Name | |
|---|---|
| `VIC` (`$D000`) | `Sprite[8]{X,Y}`, `SpriteXMSB`, `Control1`, `Raster`, `SpriteEnable`, `Control2`, `SpriteExpandY`, `Memory`, `IRQStatus`, `IRQEnable`, `SpritePriority`, `SpriteMulticolor`, `SpriteExpandX`, `SpriteCollision`, `SpriteBgCollision`, `Border`, `Background[4]`, `SpriteMC[2]`, `SpriteColor[8]` |
| `SID` (`$D400`) | `Voice[3]{Freq, Pulse, Control, AD, SR}`, `Cutoff`, `Resonance`, `ModeVolume`, `PotX`, `PotY`, `Osc3`, `Env3` |
| `CIA1`, `CIA2` | `PRA`, `PRB`, `DDRA`, `DDRB`, `TimerA`, `TimerB`, `TOD...`, `SDR`, `ICR`, `CRA`, `CRB` |
| `Screen`, `ColorRAM`, `SpritePointers`, `CPUPort` | `$0400`, `$D800`, `$07F8`, `$01` |
| Colours | `Black`, `White`, `Red`, `Cyan`, `Purple`, `Green`, `Blue`, `Yellow`, `Orange`, `Brown`, `LightRed`, `DarkGrey`, `Grey`, `LightGreen`, `LightBlue`, `LightGrey` |
| `WaitRaster(line)`, `WaitFrame()` | busy-wait for the raster beam |
| `SetVICBank(0..3)`, `SetScreen(screen, charset)`, `BankOutBASIC()` | memory layout |

### c64/kernal — KERNAL ROM

```go
kernal.Chrout(kernal.Clear)
kernal.Print("READY? ")
k := kernal.Getin()               // 0 if no key
kernal.Plot(10, 5)                // row 10, column 5
row, col := kernal.Cursor()
t := kernal.Jiffies()             // 1/60 s clock
```

| Function | ROM | |
|---|---|---|
| `Chrout(c)`, `Chrin() byte`, `Getin() byte` | `$FFD2`, `$FFCF`, `$FFE4` | character I/O |
| `Scnkey()`, `Stop() bool` | `$FF9F`, `$FFE1` | keyboard |
| `Plot(row, col)`, `Cursor() (row, col)` | `$FFF0` | cursor |
| `Setlfs(lfn, dev, sa)`, `Setnam(name)` | `$FFBA`, `$FFBD` | file parameters |
| `Open() err`, `Close(lfn)`, `Chkin(lfn) err`, `Chkout(lfn) err`, `Clrchn()`, `Clall()` | `$FFC0`... | files and channels |
| `Readst() byte` | `$FFB7` | I/O status |
| `Load(verify, addr) (err, end)`, `Save(start, end) err` | `$FFD5`, `$FFD8` | load/save memory |
| `Rdtim() (lo, mid, hi)`, `Settim(lo, mid, hi)`, `Jiffies() uint16` | `$FFDE`, `$FFDB` | jiffy clock |
| `Print(s)` | | `Chrout` for each byte |

Constants: `Return`, `Clear`, `Home`, `Up`, `Down`, `Left`, `Right`,
`RevOn`, `RevOff`, `Lowercase`, `Uppercase`, `Delete`, colour codes
`ColorWhite`..., error codes `ErrFileNotFound` (4), `ErrDeviceMissing`
(5), ...

### c64/text — the character screen

```go
text.Colors(hw.Blue, hw.Black)              // border, background
text.Clear()
text.SetColor(hw.Yellow)
text.Println("SCORE")
text.PrintUint(12345)
text.PutString(15, 12, "GAME OVER", hw.Red) // direct, cursor unchanged
text.PutChar(0, 0, 81, hw.White)            // screen code 81 = ball
text.FillRect(0, 20, 40, 5, 160, hw.Brown)  // 160 = reverse space
```

| Function | |
|---|---|
| `Print`, `Println`, `PrintUint`, `PrintInt`, `PrintHex` | through the KERNAL, at the cursor |
| `Clear`, `Locate(col, row)`, `SetColor(c)`, `Colors(border, bg)` | |
| `PutChar(col, row, code, color)`, `PutString(col, row, s, color)` | direct to screen and colour RAM |
| `Fill(code, color)`, `FillRect(col, row, w, h, code, color)`, `ScrollUp(fill, color)` | fast, through `mem.Fill/Copy` |
| `ScreenCode(petscii) byte`, `Offset(col, row) uint16` | |
| `SetScreenAddr(addr)`, `SetCharset(addr)` | move the screen or select a character set |
| `Lowercase()`, `Uppercase()` | switch the ROM character set |

### c64/sprite — hardware sprites

```go
sprite.Load(13, shipData)          // image to block 13 ($0340)
sprite.SetImage(0, 13)
sprite.SetColor(0, hw.White)
sprite.Move(0, 300, 100)           // x 0-511, y 0-255
sprite.Expand(0, true, false)
sprite.Show(0)
if sprite.Hit(sprite.Collisions(), 0) { /* sprite 0 touched another */ }
```

| Function | |
|---|---|
| `Load(block, data)` | copy up to 64 bytes to `block*64` |
| `SetImage(n, block)` | sprite pointer (screen + `$3F8`, see `PointerAddr`) |
| `Show(n)`, `Hide(n)`, `HideAll()` | |
| `Move(n, x, y)`, `X(n)`, `Y(n)` | position with the 9th X bit; the visible screen starts at 24, 50 |
| `SetColor(n, c)`, `SetMulticolor(n, on)`, `SharedColors(c1, c2)` | |
| `Expand(n, x, y)`, `Behind(n, on)` | |
| `Collisions()`, `BgCollisions()`, `Hit(mask, n)` | collision registers (cleared when read) |

### c64/gfx — bitmap graphics

```go
gfx.Hires(hw.White, hw.Black)
gfx.Line(0, 0, 319, 199)
gfx.Circle(160, 100, 50)
gfx.Pen = 0                        // erase
gfx.Plot(160, 100)
gfx.Text()                         // back to the text screen
```

| Function | |
|---|---|
| `Hires(fg, bg)`, `Multicolor(bg, c1, c2, c3)`, `Text()` | switch mode (bitmap in VIC bank 1) |
| `Clear()`, `SetColors(fg, bg)`, `SetCellColors(col, row, fg, bg)` | |
| `Pen` | 1 sets, 0 clears (hires); 0-3 in multicolour |
| `Plot(x, y)`, `Point(x, y) bool` | x 0-319 (hires) or 0-159 (multicolour) |
| `Line`, `Rect`, `FillRect`, `Circle` | |
| `ShowKoala(pic)` | show a Koala Painter file (10003 bytes) |

### c64/sound — the SID

```go
sound.Reset()
sound.Volume(15)
sound.ADSR(0, 0, 9, 0, 0)          // attack, decay, sustain, release
sound.NoteOn(0, sound.C4, sound.Triangle)
sound.NoteOff(0)
```

| Function | |
|---|---|
| `Reset()`, `Volume(v)` | |
| `Freq(voice, f)`, `PulseWidth(voice, w)`, `ADSR(voice, a, d, s, r)` | |
| `Play(voice, wave)`, `NoteOn(voice, note, wave)`, `NoteOff(voice)` | gate on/off |
| `NoteFreq(note) uint16` | PAL frequencies, note 0 = C0 ... 95 = B7 |
| `Filter(cutoff, resonance, voices, mode)` | `LowPass`, `BandPass`, `HighPass`, `FilterVoice1..3` |
| `Tune.Start(song)`, `Tune.Stop()` | play a PSID tune from a raster interrupt |

Waveforms: `Triangle`, `Sawtooth`, `Pulse`, `Noise`; control bits `Gate`,
`Sync`, `Ring`, `Test`. Notes: `C0`...`B0`, `C3`...`C5` (with sharps
`Cs4`...).

### c64/irq — raster interrupts

```go
func top()    { hw.VIC.Background[0] = hw.Blue }
func bottom() { hw.VIC.Background[0] = hw.Black }

irq.Add(50, top)       // lines in ascending order
irq.Add(100, bottom)
...
irq.Stop()
```

| Function | |
|---|---|
| `Add(line, f)` | up to 8 handlers, run in order, each at its raster line |
| `OnFrame(f)` | a handler at line 251 |
| `Stop()` | remove all, restore the KERNAL interrupt |
| `Count()` | number of handlers |

The dispatcher saves the runtime registers, so handlers are ordinary Go
functions. It programs the next handler's line before calling the current
one, so a slow handler delays the next one but never skips it. After the
last handler of the frame the KERNAL keyboard scan and clock run. The CIA
timer interrupt is off while handlers are installed.

### c64/input — joystick and keyboard

```go
j := input.Joy(2)
if j&input.Left != 0 { x-- }
if j&input.Fire != 0 { shoot() }
k := input.WaitKey()
```

`Joy(port)` returns `Up|Down|Left|Right|Fire` bits; `Key()` returns the
next key or 0; `WaitKey()` waits for one; `Pressed(row, col)` tests a key
in the keyboard matrix.

### c64/dos — disk drives

```go
end, err := dos.Load("LEVEL1", 8, 0xc000)
err = dos.Save("SCORES", 8, 0xc000, 0xc100)   // end is exclusive
err = dos.Command(8, "I0")
err = dos.Scratch(8, "OLD")
var buf [40]byte
n, code := dos.Status(8, buf[:])                // "00, OK,00,00", code 0
```

| Function | |
|---|---|
| `Load(name, dev, addr)`, `LoadAbs(name, dev)`, `Save(name, dev, start, end)` | memory |
| `Command(dev, cmd)`, `Scratch(dev, name)`, `Rename(dev, from, to)` | command channel |
| `Status(dev, buf) (n, code)` | drive error message and number |
| `Open(lfn, dev, sa, name) (File, err)` | sequential and other files |
| `File.Get() (b, ok)`, `File.Read(buf) n`, `File.Write(b)`, `File.WriteString(s)`, `File.EOF()`, `File.Close()` | |
| `OpenDir(lfn, dev) (*Dir, err)`, `Dir.Next(&entry) bool`, `Dir.Header`, `Dir.Free`, `Dir.Close()` | directory |

Errors are KERNAL error codes (0 = ok). Errors that the drive reports,
like "62, FILE NOT FOUND" while writing, are read with `Status`.

### c64/mem — raw memory

```go
mem.Poke(0xd020, 0)
v := mem.Peek(0xdc00)
mem.Fill(0x0400, 1000, 32)          // clear the screen
mem.Copy(0xc000, 0x0400, 1000)      // save it
buf := mem.Bytes(0xc000, 256)       // a slice over memory
buf[0] = 1
```

### c64/sys — program control

`Exit()` returns to BASIC, `Sei()`/`Cli()` change the interrupt flag,
`Jsr(addr, a)` calls machine code at `addr` with `A = a`.

---

## 9. Cookbook

All programs in this section are complete and compile as they are.

### A moving sprite with the joystick

```go
package main

import (
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/input"
	"github.com/guidobonerz/c64_go/c64/sprite"
)

var box = [63]byte{
	0xff, 0xff, 0xff, 0x80, 0x00, 0x01, 0x80, 0x00, 0x01, 0x80, 0x00, 0x01,
	0x80, 0x00, 0x01, 0x80, 0x00, 0x01, 0x80, 0x00, 0x01, 0x80, 0x00, 0x01,
	0x80, 0x00, 0x01, 0x80, 0x00, 0x01, 0x80, 0x00, 0x01, 0x80, 0x00, 0x01,
	0x80, 0x00, 0x01, 0x80, 0x00, 0x01, 0x80, 0x00, 0x01, 0x80, 0x00, 0x01,
	0x80, 0x00, 0x01, 0x80, 0x00, 0x01, 0x80, 0x00, 0x01, 0x80, 0x00, 0x01,
	0xff, 0xff, 0xff,
}

func main() {
	sprite.Load(13, box[:])
	sprite.SetImage(0, 13)
	sprite.SetColor(0, hw.Yellow)
	sprite.Show(0)
	x, y := uint16(172), byte(140)
	for {
		hw.WaitFrame()
		j := input.Joy(2)
		if j&input.Left != 0 && x > 24 {
			x--
		}
		if j&input.Right != 0 && x < 320 {
			x++
		}
		if j&input.Up != 0 && y > 50 {
			y--
		}
		if j&input.Down != 0 && y < 229 {
			y++
		}
		sprite.Move(0, x, y)
	}
}
```

### Raster bars

Each handler changes the background colour at its line. The handlers are
tiny and call nothing, so they cannot collide with the main program. A Go
handler costs about 6 raster lines of overhead (saving the runtime
registers, the call), so keep handlers a few lines further apart than
that.

```go
package main

import (
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/irq"
	"github.com/guidobonerz/c64_go/c64/kernal"
)

func red()    { hw.VIC.Background[0] = hw.Red }
func orange() { hw.VIC.Background[0] = hw.Orange }
func yellow() { hw.VIC.Background[0] = hw.Yellow }
func black()  { hw.VIC.Background[0] = hw.Black }

func main() {
	irq.Add(100, red)
	irq.Add(116, orange)
	irq.Add(132, yellow)
	irq.Add(148, black)
	for kernal.Getin() == 0 {
	}
	irq.Stop()
}
```

### Drawing on the bitmap

```go
package main

import (
	"github.com/guidobonerz/c64_go/c64/gfx"
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/input"
)

func main() {
	hw.VIC.Border = hw.Black
	gfx.Hires(hw.LightGreen, hw.Black)
	for i := int16(0); i < 320; i += 16 {
		gfx.Line(i, 0, 319-i, 199)
	}
	for r := int16(10); r <= 60; r += 10 {
		gfx.Circle(160, 100, r)
	}
	input.WaitKey()
	gfx.Text()
}
```

### Playing notes

```go
package main

import (
	"github.com/guidobonerz/c64_go/c64/kernal"
	"github.com/guidobonerz/c64_go/c64/sound"
)

var tune = [...]byte{sound.C4, sound.E4, sound.G4, sound.C5}

func wait(j uint16) {
	start := kernal.Jiffies()
	for kernal.Jiffies()-start < j {
	}
}

func main() {
	sound.Reset()
	sound.Volume(15)
	sound.ADSR(0, 0, 8, 6, 4)
	for _, n := range tune {
		sound.NoteOn(0, n, sound.Sawtooth)
		wait(20)
		sound.NoteOff(0)
		wait(5)
	}
	sound.Reset()
}
```

### Playing a SID tune

Put a PSID file next to `main.go`. The tune is placed at its own load
address, so it must load **above the end of the program and its BSS**.
Many tunes load at `$1000`, which is inside even a small c64_go program.
Relocate those (for example with sidreloc) to `$8000` or higher.
Otherwise the assembler stops with:

```
error: assert failed: c64_go: program overlaps tune.sid at $1000
```

```go
package main

import (
	"github.com/guidobonerz/c64_go/c64/input"
	"github.com/guidobonerz/c64_go/c64/sound"
	"github.com/guidobonerz/c64_go/c64/text"
)

//c64:sid tune.sid
var music sound.Tune

func main() {
	text.Println("PLAYING - PRESS A KEY")
	music.Start(music.StartSong - 1)
	input.WaitKey()
	music.Stop()
}
```

### Saving and loading a high score

```go
package main

import (
	"github.com/guidobonerz/c64_go/c64/dos"
	"github.com/guidobonerz/c64_go/c64/text"
	"unsafe"
)

var hiscore uint16

func save() byte {
	addr := uint16(uintptr(unsafe.Pointer(&hiscore)))
	dos.Scratch(8, "HISCORE")
	return dos.Save("HISCORE", 8, addr, addr+2)
}

func load() {
	addr := uint16(uintptr(unsafe.Pointer(&hiscore)))
	if _, err := dos.Load("HISCORE", 8, addr); err != 0 {
		hiscore = 0
	}
}

func main() {
	load()
	text.Print("HISCORE: ")
	text.PrintUint(hiscore)
	text.Println("")
	hiscore += 100
	if save() != 0 {
		text.Println("SAVE FAILED")
	}
}
```

### Writing and reading a sequential file

```go
package main

import (
	"github.com/guidobonerz/c64_go/c64/dos"
	"github.com/guidobonerz/c64_go/c64/text"
)

func main() {
	dos.Scratch(8, "NOTES")
	f, err := dos.Open(2, 8, 2, "NOTES,S,W")
	if err != 0 {
		text.Println("CANNOT OPEN")
		return
	}
	f.WriteString("C64 GO WAS HERE")
	f.Close()

	f, _ = dos.Open(2, 8, 2, "NOTES,S,R")
	var buf [40]byte
	n := f.Read(buf[:])
	f.Close()
	text.Println(string(buf[:n]))
}
```

### Listing the directory

```go
package main

import (
	"github.com/guidobonerz/c64_go/c64/dos"
	"github.com/guidobonerz/c64_go/c64/text"
)

func main() {
	d, err := dos.OpenDir(2, 8)
	if err != 0 {
		text.Println("NO DRIVE")
		return
	}
	text.Println(d.Header.NameString())
	var e dos.DirEntry
	for d.Next(&e) {
		text.PrintUint(e.Blocks)
		text.Print(" ")
		text.Println(e.NameString())
	}
	d.Close()
	text.PrintUint(d.Free)
	text.Println(" BLOCKS FREE")
}
```

### A custom character set

Copy the ROM character set to RAM, change a character, and switch to it.
The character ROM is only visible to the CPU with the I/O area switched
off, so interrupts must be off while copying.

```go
package main

import (
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/input"
	"github.com/guidobonerz/c64_go/c64/mem"
	"github.com/guidobonerz/c64_go/c64/sys"
	"github.com/guidobonerz/c64_go/c64/text"
)

const charset = 0x3000

var smiley = [8]byte{0x3c, 0x42, 0xa5, 0x81, 0xa5, 0x99, 0x42, 0x3c}

func main() {
	sys.Sei()
	hw.CPUPort = 0x33 // character ROM at $D000
	mem.Copy(charset, 0xd000, 2048)
	hw.CPUPort = hw.AllROMs
	sys.Cli()
	copy(mem.Bytes(charset+1*8, 8), smiley[:]) // screen code 1 = "A"
	text.SetCharset(charset)
	text.Println("AAA")
	input.WaitKey() // returning to BASIC restores the ROM character set
}
```

### Using `print` for debugging

`print` and `println` write through the KERNAL and accept strings,
integers up to 32 bit and booleans. They are the quickest way to look
inside a program:

```go
package main

func main() {
	var x uint16 = 1000
	var y int8 = -5
	println("X =", x, "Y =", y, x > 999)
}
```

---

## 10. Inside the compiler

```
Go source
  │  lexer.rs   tokens, automatic semicolons, comments (directives)
  │  parser.rs  syntax tree (ast.rs); //go:build lines decide which files count
  ▼
loader.rs   go.mod, import paths → your module on disk or the embedded library
  │
  ▼
check.rs    types.rs: name resolution, types (int = 2 bytes), untyped constants,
  │         generic instantiation; records type, constant and meaning of
  │         every expression
  ▼
codegen.rs  opnd.rs: reachable functions only; frames, data, BSS; 6510 code
  │         from the typed tree; runtime.rat and the packages' .rat files
  ▼
rat build -f prg|d64  →  program file
```

### What the code looks like

For this program:

```go
package main

import "github.com/guidobonerz/c64_go/c64/hw"

func add(a, b byte) byte { return a + b }

func main() {
	hw.VIC.Border = add(2, 3)
}
```

`c64_go asm` prints (excerpt):

```
hw__VIC = $d000

main__add:
; main.go:5
        clc
        lda main__add__f          ; parameter a
        adc main__add__f+1        ; parameter b
        sta main__add__f+2        ; result
        rts

main__main:
; main.go:8
        lda #$02
        sta main__add__f          ; argument a into add's frame
        lda #$03
        sta main__add__f+1        ; argument b
        jsr main__add
        lda main__add__f+2        ; result
        sta main__main__t
        sta hw__VIC+32            ; $d020
        rts

; ---- bss (not part of the file) ----
__bss = *
main__add__f = __bss + 160
main__main__f = __bss + 163
```

Points to notice:

* Variables have fixed slots in their function's frame. Constants stay
  immediates; addresses of globals and fields stay constant labels
  (`hw__VIC+32`), and accesses through them use absolute addressing.
* An expression is computed straight into its destination where that is
  safe: `return a + b` writes the result slot, an assignment the variable.
* Conditions (`&&`, `||`, `!`, comparisons) compile to branches, without a
  bool value in between.
* Indexing a small array uses `abs,y` addressing. Other pointer accesses
  go through `zp_ptr0` with `(zp),y`.
* A peephole pass removes jumps to the next line, unreachable `rts` and
  reloads of values that are still in A.
* The source line of each Go statement is a comment, so the listing and
  VICE labels from rat map back to the Go code.

### Source layout

| Path | |
|---|---|
| `src/main.rs` | the command line, the call to rat |
| `src/lexer.rs`, `src/parser.rs`, `src/ast.rs` | Go syntax |
| `src/loader.rs` | modules, packages, build tags, embedded library (`build.rs`) |
| `src/types.rs`, `src/check.rs` | types, sizes, constants, type checker |
| `src/codegen.rs`, `src/opnd.rs` | code generation, operands and addressing |
| `src/runtime.rat` | the runtime |
| `src/petscii.rs`, `src/sid.rs` | string conversion, PSID files |
| `c64/...` | the library (Go and rat assembly) |
| `tests/e2e.rs`, `tests/programs` | end-to-end tests |

---

## 11. Testing

```
cargo test --release
```

The end-to-end tests in `tests/e2e.rs` compile the programs in
`tests/programs`, assemble them with rat, and run them in mimic's
headless C64. Each program ends by turning the border **green** if all
its checks passed and **red** otherwise; the test reads the colour from a
snapshot of the last frame.

```go
func check(n byte, ok bool) {
	if !ok {
		print("FAIL ", n, "\n")
		failed = true
	}
}
```

| Test | Covers |
|---|---|
| `core` | 8/16/32-bit arithmetic, shifts, structs, methods, slices, strings, `range`, switch, generics, builtins, function values |
| `libs` | text, mem, sprites, sound, KERNAL, raster interrupts, bitmap drawing |
| `dos` | save, load, sequential files, directory, scratch on a D64 in drive 8 |
| `examples` | every program in `examples/` builds |
| `errors` | programs that must be rejected, with their messages |

The tools come from environment variables, or from the release builds of
rat and mimic next to the c64_go repository:

| Variable | Default |
|---|---|
| `C64GO_RAT` | `../rat/target/release/rat(.exe)` |
| `C64GO_MIMIC_HEADLESS` | `../mimic/target/release/mimic-headless(.exe)` |
| `C64GO_ROM_DIR` | `~/.mimic/roms` |

Tests skip when a tool is missing. To write your own test program, copy
the `check` pattern and run it by hand:

```
c64_go build -o t.prg ./mytest
mimic-headless --machine c64 --rom-dir ~/.mimic/roms --prg t.prg --frames 300 --snapshot t.png
```

---

## 12. Troubleshooting

| Message | Cause and fix |
|---|---|
| `package "fmt" is not available` | only `unsafe` and `c64/...` can be imported; use `text` or `println` |
| `append needs a heap` | use an array and a length counter, or a slice of an array |
| `interfaces and type assertions are not supported` | `panic("text")` and `println` work without interfaces |
| `recursion is not supported (static frames): a -> b -> a` | rewrite as a loop with an explicit stack array |
| `cannot use 70000 (untyped constant 70000) as int value (overflows)` | `int` is 16 bit; use `uint32` |
| `c64_go: program overlaps matrix at $4000` | the program is too large for `c64/gfx`; reduce it or move data above `$8000` |
| `cannot run rat` | put rat on the `PATH` or set `C64GO_RAT` |
| text shows graphics characters | the string was written for the other character set: use `-charset mixed` with `text.Lowercase()`, or the default with upper case |
| the program hangs after `irq.Add` | a handler calls a function the main program is also running; see the warning and keep handlers small |

---

## 13. Limitations and roadmap

The compiler produces correct but large and slow code: values go through
memory, and conditional branches are long branches. The next steps, in
order:

1. Overlay the frames of functions that are never active at the same
   time, and put small, hot frames in zero page.
2. Keep values in A, X and Y across instructions; narrow `int` arithmetic
   to 8 bit where the value range allows it; use short branches when the
   target is near.
3. Interfaces with static dispatch, closures without escaping variables,
   generic types, `append` with a bump allocator.
4. A sprite multiplexer, assembly `Plot`/`Line`, character set helpers.
5. C128 and VIC-20 targets (rat supports both platforms already).
