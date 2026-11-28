# c64_go

c64_go compiles Go programs for the Commodore 64. The compiler is written
in Rust without dependencies: it parses and type-checks a subset of Go
(goroutines included), generates 6510 assembly in the [rat](../rat)
dialect, optimizes it, and lets `rat` build a `.prg` or `.d64`, which runs
in [mimic](../mimic) or on a real C64. A library in Go and assembly covers
the machine: text, sprites, bitmap and 3D graphics, sound, raster
interrupts, disk drives and extension hardware.

```go
package main

import (
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/sprite"
)

func main() {
	println("hello from c64_go")
	hw.VIC.Border = hw.Green    // lda #5 / sta $d020
	sprite.Move(0, 160, 120)
	sprite.Show(0)
}
```

```
c64_go build -o hello.prg ./examples/hello
c64_go run ./examples/sprites          # build and start mimic
c64_go asm ./examples/hello            # print the generated assembly
c64_go build -o game.d64 .             # D64 with the program
```

**Documentation:** [docs/c64_go-guide.md](docs/c64_go-guide.md), also as
[PDF](docs/c64_go-guide.pdf): installation, the supported Go subset with
goroutines, memory model, directives, assembly functions, the library
reference with every function, a cookbook with complete programs,
compiler internals and testing.

## Installation

```
cargo install --path .
```

The library (`c64/...`) is embedded in the binary. c64_go also needs
`rat` (on the `PATH`, in `C64GO_RAT` or given with `-rat`), and `mimic` for
`c64_go run` (`C64GO_MIMIC` or `-mimic`). Go is not needed to compile, but
gopls and `go vet` work on c64_go programs because the library also builds
on the host.

A program is a Go module:

```
module mygame

go 1.22

require github.com/guidobonerz/c64_go v0.0.0
replace github.com/guidobonerz/c64_go => ../c64_go   // for gopls
```

`C64GO_ROOT` points c64_go at a library checkout instead of the embedded copy.

## How it works

```
Go source → lexer, parser → type checker (int = 16 bit, untyped constants, generics)
          → code generator (one function at a time) → optimizer (per function)
          → frames, data, start code, runtime sections → rat → .prg / .d64
```

* **Types:** `int`, `uint`, `uintptr` and pointers are 16 bit; `int8`..`uint32`
  work, `int64` only for add, subtract, logic and compare. Strings are
  (pointer, length), slices (pointer, length, capacity), no padding.
* **Static frames:** every function has its parameters, locals and
  temporaries at fixed addresses, so recursion is rejected at compile
  time. The frames are overlaid along the call graph (functions that are
  never active together share memory) and placed in the zero page as far
  as it has room.
* **Calls:** up to three bytes of arguments and of results travel in A, X
  and Y, for compiled functions and assembly functions alike.
* **Goroutines:** `go f(args)` starts a task with its own 64 bytes of the
  6510 stack; the timer interrupt switches round-robin between `main` and
  up to three goroutines. Because frames are static, a task needs no
  other memory, and a function runs in one task at a time. There are no
  channels: tasks share package variables.
* **No heap:** `new`, `&T{}`, `make` with a constant size and slice literals
  get one static buffer per site. `append`, string concatenation, maps,
  interfaces, closures, channels, `select`, `defer` and floats are compile
  errors. `string(bytes)` shares the bytes.
* **Package variables** with constant values (tables, composite literals,
  strings) are stored as data and cost no code; those that start as zero
  are not in the file and are cleared at start.
* **Strings** are converted to PETSCII (`-charset upper|mixed`).
* **Optimizer** (`src/opt.rs`), on the assembly of each function: short
  branches, jump threading, tail calls, loop tests at the bottom; a
  forward pass that follows the values in A, X, Y and in the function's
  variables; a backward liveness pass that removes dead stores and
  computations.
* **Runtime** (`src/runtime.rat`): multiply and divide for 8, 16 and 32
  bits, memcpy, string compare, `print`/`println`, panic, the task switch.
  Only the routines a program refers to are included. The start and exit
  code is generated per program: it saves and restores only what the
  program touches (zero page, IRQ vector, VIC registers, SID), so programs
  return to BASIC cleanly. The smallest program, `examples/border`, is 24
  bytes.

Directives: `//c64:at $d020` (fixed address, volatile), `//c64:zp`,
`//c64:align n`, `//go:embed file` (with `//c64:at` the contents go to that
address), `//c64:sid file.sid`. Functions without a body are written in a
`.rat` file next to them (label `pkg__Name`, arguments in A/X/Y). A `.rat`
file can be divided into sections with `;;;` lines; a program then gets
only the sections it refers to.

## Library

Import path prefix: `github.com/guidobonerz/c64_go/`. A program contains
only what it calls, so importing a package costs nothing by itself. The
guide (chapter 8) lists every function.

| Package | For | Contents |
|---|---|---|
| `c64/hw` | hardware registers | VIC-II, SID and CIA as structs, screen, colour RAM, colours, `RasterLine`, raster waits, VIC bank and screen setup |
| `c64/kernal` | KERNAL ROM | CHROUT, CHRIN, GETIN, PLOT, SETLFS, SETNAM, OPEN, CLOSE, CHKIN, CHKOUT, LOAD, SAVE, READST, the jiffy clock |
| `c64/text` | the character screen | print, cursor, colours, `PutChar`/`PutString`/`PutCodes`, fills, scrolling, screen codes, ASCII to PETSCII, character sets (`CopyCharROM`, `DefineChar`) |
| `c64/conv` | numbers as text | decimal (also padded), `Hex8/16/32`, `Bin8/16`, print variants, a fixed `Buf` |
| `c64/ui` | boxes on the text screen | `Frame`, `Panel`, `TitledFrame`, `TitledPanel`; square or round corners |
| `c64/sprite` | hardware sprites | images, position (9-bit X), colours, multicolour, expansion, priority, collisions |
| `c64/gfx` | bitmap graphics | hires and multicolour: `Plot`, `Point`, `Line`, `FLine`, `HLine`, `VLine`, `Rect`, `FillRect`, `Circle`, cell colours, Koala pictures, clipping, double buffering; the same in a character set of 16 x 16 characters (`HiresChars`, `MulticolorChars`) |
| `c64/gfx/unclipped` | | `Use()`: drawing without the checks against the screen, smaller and faster |
| `c64/g3d` | bodies in three dimensions | corners, faces and edges on the screens of `gfx`: rotation matrix, hidden edges, parallel projection or a vanishing point; a cube and a pyramid |
| `c64/g3d/fastlines` | | `Use()`: faster flat lines for the edges |
| `c64/sound` | the SID | voices, ADSR, `Tone`, notes and frequency constants, filter; PSID tunes from an interrupt |
| `c64/irq` | raster interrupts | Go functions as handlers, up to eight per frame; works together with goroutines |
| `c64/input` | joystick and keyboard | joysticks, keyboard buffer, key matrix |
| `c64/dos` | disk drives | load, save, sequential files, drive commands and status, the directory |
| `c64/mem` | raw memory | `Peek`/`Poke`, `PeekWord`/`PokeWord`, `Copy`, `Fill`, memory as a slice |
| `c64/sys` | program control | `Exit`, `Panic`, `Sei`/`Cli`, `DisableInterrupts`/`RestoreInterrupts`, machine-code calls with registers (`Jsr`, `Call`) |

For hardware that not every C64 has:

| Package | Hardware | Contents |
|---|---|---|
| `c64/sd2iec` | SD2IEC | detection, directories, disk images (D64, D71, D81), settings |
| `c64/uci` | 1541 Ultimate-II(+), Ultimate 64 command interface | files on its storage, TCP/UDP sockets, control |
| `c64/wic64` | WiC64 WiFi module | HTTP GET/POST, one TCP connection, network information |
| `c64/uaudio` | Ultimate Audio sampler | seven voices playing samples from REU memory (not tested on hardware) |

`uci` and `wic64` convert `string` parameters from PETSCII to ASCII; byte
slices go out as they are.

## Examples

All in `examples/`:

| Example | Shows | Main packages |
|---|---|---|
| `border` | the smallest program: a green border | `hw` |
| `hello` | `println`, a loop, Fibonacci numbers | `hw` |
| `joystick` | a ball moved with the joystick, pressed keys | `input`, `text` |
| `ui` | boxes on the text screen, with titles, a panel on top | `ui`, `text` |
| `music` | a melody with a bass, timed with the jiffy clock | `sound`, `kernal` |
| `sprites` | a sprite moved with the joystick, a raster interrupt behind the score line | `sprite`, `irq`, `input` |
| `rasterbars` | three colour bars; a stable raster interrupt in assembly, the colour table from Go | assembly function, `hw` |
| `scroller` | a horizontal soft scroll of one row with two raster interrupts | `irq`, `hw` |
| `drawing` | lines, rectangles and circles on the hires bitmap | `gfx` |
| `cube3d` | a turning cube without its hidden edges, with double buffering | `g3d`, `gfx` |
| `perspective` | a turning bar with a vanishing point; fire shows it without | `g3d`, `gfx`, `input` |
| `icosahedron` | a turning body of 20 triangles, a `Shape` of its own | `g3d`, `gfx` |
| `icosahedron_chars`, `icosahedron_mc` | the same body in a hires / multicolour character set of 16 x 16 characters | `g3d`, `gfx` |
| `diagonal` | the whole screen scrolling diagonally over a pattern, custom character set | `hw`, `mem` |
| `mandelbrot`, `mandelbrot_mc` | the Mandelbrot set in fixed point: on the text screen, on the multicolour bitmap | `text`, `gfx` |
| `julia`, `julia_mc` | a Julia set, in the same two ways | `text`, `gfx` |
| `pi` | 100 digits of pi with 32-bit arithmetic | `kernal` |
| `dir` | the directory of drive 8 and the drive status | `dos` |
| `sd2iec` | directories of an SD2IEC | `sd2iec`, `dos` |
| `uci` | the Ultimate command interface: identity, clock, directory, a file | `uci` |
| `wic64` | the WiFi module: its state, a text from the web | `wic64` |

```
c64_go run ./examples/cube3d
```

## Size and speed

Measured with `pwsh bench/run.ps1` against rust64 (`../c64_rust`, `cargo c64
build --release`) and oscar64 (`-Os`, the C ports in `c64_rust/bench`).
The same examples on all three sides; less is better in every column.

**Speed.** CPU cycles of the measured work, counted by CIA 2's timers in
mimic's emulated PAL C64. The checksums (the digits of pi, the sum of all
rounds) are the same on all three sides.

| Program | c64_go | rust64 | oscar64 `-Os` | c64_go needs |
|---|---:|---:|---:|---|
| pi (100 digits, 32-bit multiply and divide) | **14 302 832** | 14 480 741 | 14 553 959 | 1.2% fewer than rust64, 1.7% fewer than oscar64 |
| mandelbrot (PETSCII, 16-bit fixed point) | **17 494 254** | 17 889 254 | 18 817 639 | 2.2% and 7.0% fewer |
| julia (PETSCII) | **23 272 300** | 23 722 172 | 24 981 058 | 1.9% and 6.8% fewer |
| drawing (lines, rectangle, circles, cell colours) | **760 301** | 764 633 | 968 876 | 0.6% and 21.5% fewer |

In drawing the library's assembly does the work; its one phase of compiled
code (40 calls of `gfx.SetCellColors`) takes 6918 cycles against 1142 in
rust64, which inlines the call.

**Size.** Bytes of the `.prg`.

| Example | c64_go | rust64 | oscar64 `-Os` | c64_go against rust64 | against oscar64 |
|---|---:|---:|---:|---|---|
| border | 24 | 20 | 142 | 20% larger | 83% smaller |
| hello | 237 | 362 | 553 | 35% smaller | 57% smaller |
| joystick | 775 | 761 | 732 | 2% larger | 6% larger |
| ui | 1208 | 1050 | 954 | 15% larger | 27% larger |
| music | 738 | 844 | 559 | 13% smaller | 32% larger |
| sprites | 1454 | 1043 | 1132 | 39% larger | 28% larger |
| rasterbars | 1614 | 1204 | 1096 | 34% larger | 47% larger |
| scroller | 1504 | 1247 | 1355 | 21% larger | 11% larger |
| drawing | 1998 | 1967 | 3147 | 2% larger | 37% smaller |
| diagonal | 1335 | 1265 | 1126 | 6% larger | 19% larger |
| mandelbrot | 925 | 819 | 938 | 13% larger | 1% smaller |
| julia | 931 | 827 | 949 | 13% larger | 2% smaller |
| pi | 1153 | 1380 | 1250 | 16% smaller | 8% smaller |
| dir | 1247 | 1213 | 1320 | 3% larger | 6% smaller |
| sd2iec | 2062 | 2225 | 1886 | 7% smaller | 9% larger |
| cube3d | 3873 | 3698 | | 5% larger | |
| perspective | 4344 | 4024 | | 8% larger | |
| icosahedron | 4174 | 3914 | | 7% larger | |
| uci | 2129 | 1954 | | 9% larger | |
| wic64 | 2093 | 1698 | | 23% larger | |
| **the 15 with a C port** | **17 205** | 16 227 | 17 139 | 6% larger | the same |
| **all 20** | **33 818** | 31 515 | | 7% larger | |

Where c64_go is larger, the difference is mostly calls with many constant
arguments (`text.PutString` takes seven bytes, stored one by one), the
raster interrupt dispatcher, and small library functions that rust64
inlines. The original compiler (before the optimizer, zero-page frames and
the sectioned library) built hello in 1099 bytes, sprites in 3343 and
drawing in 4304.

## Testing

```
cargo test --release
```

`tests/e2e.rs` compiles the programs in `tests/programs`, assembles them
with rat and runs them in mimic's headless C64; each program turns the
border green when all its checks pass. There is one test per program:

| Program | Covers |
|---|---|
| `core` | the language |
| `gor` | goroutines, also together with raster interrupts |
| `libs`, `libs2` | the library: text, mem, sprites, sound, KERNAL, raster interrupts, conv, sys |
| `dos` | file I/O on a D64 in drive 8 |
| `gfx`, `gfx/chars`, `gfx/unclipped` | drawing on the bitmaps, in character sets, without clipping |
| `g3d`, `g3d/fast`, `g3d/mc` | 3D bodies; with `fastlines`; in multicolour |
| `ui` | boxes |
| `sd2iec`, `uci`, `wic64` | the packages against mimic's emulated devices |
| `uaudio` | what can be checked without a sampler |

A test that needs an emulated device lists the options for mimic in a
`mimic.args` file next to it (`{dir}` is its directory). Two more tests:
`examples` builds every example, and `errors` checks that unsupported
programs are rejected with the right message.

`bench/run.ps1` compares size and speed with rust64 and oscar64.

Tools: `C64GO_RAT`, `C64GO_MIMIC_HEADLESS`, `C64GO_ROM_DIR`, or
`../rat/target/release`, `../mimic/target/release` and `~/.mimic/roms`.

## Source

| | |
|---|---|
| `src/lexer.rs`, `src/parser.rs`, `src/ast.rs` | Go syntax |
| `src/loader.rs`, `build.rs` | modules, packages, build tags, embedded library |
| `src/types.rs`, `src/check.rs` | types, sizes, constants, type checker |
| `src/codegen.rs`, `src/opnd.rs` | 6510 code generation, frames, start and exit code |
| `src/opt.rs` | the optimizer over the assembly of each function |
| `src/runtime.rat` | runtime, in sections |
| `src/petscii.rs`, `src/sid.rs` | string conversion, PSID files |
| `c64/` | the C64 library (Go and rat assembly) |
| `examples/` | example programs |
| `tests/` | end-to-end tests and their programs |
| `bench/` | size and speed against rust64 and oscar64 (`run.ps1`) |
| `docs/` | user guide (Markdown and PDF), `make_pdf.py` |

## Roadmap

Done: frames overlaid along the call graph and in the zero page, values
kept in registers, short branches, drawing in assembly, goroutines.

Open:

1. Narrow `int` arithmetic to 8 bit where the value range allows it.
2. Inline small functions.
3. Interfaces with static dispatch, closures, generic types, `append` with a
   bump allocator.
4. Channels for goroutines.
5. A sprite multiplexer.
6. C128 and VIC-20 targets.
