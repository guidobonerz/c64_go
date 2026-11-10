# c64_go

c64_go compiles Go programs for the Commodore 64. The compiler is written
in Rust without dependencies: it parses and type-checks a subset of Go,
generates 6510 assembly in the [rat](../rat) dialect, and lets `rat` build
a `.prg` or `.d64`, which runs in [mimic](../mimic) or on a real C64.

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
[PDF](docs/c64_go-guide.pdf): installation, the supported Go subset,
memory model, directives, assembly functions, library reference, a
cookbook with complete programs, compiler internals and testing.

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
          → code generator (static frames, constant data) → rat → .prg / .d64
```

* **Types:** `int`, `uint`, `uintptr` and pointers are 16 bit; `int8`..`uint32`
  work, `int64` only for add, subtract, logic and compare. Strings are
  (pointer, length), slices (pointer, length, capacity), no padding.
* **Static frames:** every function has its parameters, results, locals and
  temporaries at fixed addresses after the program. Recursion is rejected
  at compile time.
* **No heap:** `new`, `&T{}`, `make` with a constant size and slice literals
  get one static buffer per site. `append`, string concatenation, maps,
  interfaces, closures, goroutines, channels, `defer` and floats are compile
  errors. `string(bytes)` shares the bytes.
* **Constant package variables** (tables, composite literals, strings) are
  stored as data and cost no code.
* **Strings** are converted to PETSCII (`-charset upper|mixed`).
* **Runtime** (`src/runtime.rat`, about 800 bytes): 16/32-bit multiply and
  divide, memcpy, string compare, `print`/`println`, panic. It saves and
  restores the BASIC zero page and the VIC state, so programs return to
  BASIC cleanly.

Directives: `//c64:at $d020` (fixed address, volatile), `//c64:zp`,
`//c64:align n`, `//go:embed file` (with `//c64:at` the contents go to that
address), `//c64:sid file.sid`. Functions without a body are written in a
`.rat` file next to them (label `pkg__Name`, arguments in A/X/Y).

## Library

| Package | Contents |
|---|---|
| `c64/hw` | VIC, SID, CIA1/2 register structs, screen, colour RAM, colours, raster waits, VIC bank |
| `c64/kernal` | CHROUT, CHRIN, GETIN, PLOT, SETLFS, SETNAM, OPEN, CLOSE, CHKIN, CHKOUT, LOAD, SAVE, READST, clock, ... |
| `c64/text` | printing, screen codes, colours, rectangles, scrolling, character sets |
| `c64/sprite` | position (9-bit X), colours, multicolour, expand, priority, collisions, image data |
| `c64/gfx` | hires and multicolour bitmap: plot, line, rect, circle, Koala pictures |
| `c64/sound` | voices, envelopes, filter, PAL note table, PSID tunes from an interrupt |
| `c64/irq` | chained raster interrupts calling Go functions |
| `c64/input` | joysticks, keyboard |
| `c64/dos` | load, save, sequential files, drive commands and status, directory |
| `c64/mem`, `c64/sys` | peek, poke, copy, fill; exit to BASIC, SEI/CLI, machine-code calls |

## Examples

`examples/hello` (println, Fibonacci), `examples/sprites` (joystick sprite
and raster interrupt), `examples/drawing` (hires bitmap), `examples/music`
(SID melody), `examples/dir` (directory listing).

## Testing

```
cargo test --release
```

`tests/e2e.rs` compiles the programs in `tests/programs`, assembles them
with rat and runs them in mimic's headless C64; each program turns the
border green when all its checks pass. `core` covers the language, `libs`
the libraries (including raster interrupts and bitmap drawing), `dos`
file I/O on a D64 in drive 8. The test also builds every example and
checks that unsupported programs are rejected with the right message.

Tools: `C64GO_RAT`, `C64GO_MIMIC_HEADLESS`, `C64GO_ROM_DIR`, or
`../rat/target/release`, `../mimic/target/release` and `~/.mimic/roms`.

## Source

| | |
|---|---|
| `src/lexer.rs`, `src/parser.rs`, `src/ast.rs` | Go syntax |
| `src/loader.rs`, `build.rs` | modules, packages, build tags, embedded library |
| `src/types.rs`, `src/check.rs` | types, sizes, constants, type checker |
| `src/codegen.rs`, `src/opnd.rs` | 6510 code generation |
| `src/runtime.rat` | runtime |
| `c64/` | the C64 library (Go and rat assembly) |
| `docs/` | user guide (Markdown and PDF), `make_pdf.py` |

## Roadmap

1. Overlay the frames of functions that are never active at the same time;
   hot frames in zero page.
2. Keep values in registers, narrow `int` arithmetic to 8 bit, short branches.
3. Interfaces with static dispatch, closures, generic types, `append` with a
   bump allocator.
4. Sprite multiplexer, assembly `Plot`/`Line`.
5. C128 and VIC-20 targets.
