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

This guide explains how to install c64_go, which part of Go it supports
(goroutines included), how the generated program uses the machine, and how
to use the C64 library for text, sprites, bitmap and 3D graphics, sound,
interrupts, disk access and extension hardware.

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

Do not keep the generated assembly as a `.rat` file inside the package
directory: every `.rat` file there belongs to the package (see
[Assembly functions](#7-assembly-functions)) and would be assembled into
the next build.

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
can. The difference is in what the C64 can run without a heap and a
garbage collector.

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
* Function values of type `func()`, for interrupt handlers and goroutines.
* **Goroutines**: `go f(args)`, up to three besides `main` (see
  [Goroutines](#goroutines)).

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
faster on the 6510. A 32-bit product of two 16-bit values is cheapest
written as `int32(x) * int32(y)`: the compiler then uses a 16 x 16 → 32
bit multiplication.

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
| channels, `select`, `sync` | goroutines share data through package variables |
| `defer`, `recover`, `goto` | not implemented |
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
* **Goroutines** are tasks switched by the timer interrupt, at most three
  besides `main`, without channels (see below).

### Goroutines

`go f(args)` starts `f` as a task of its own. `f` can be a function, a
method (`go p.Run()`) or a `func()` value. The arguments are evaluated in
the task that starts the goroutine, as in Go.

```go
package main

import "github.com/guidobonerz/c64_go/c64/sys"

var counts [2]uint16
var done [2]bool
var total uint16

// Frames are static: a function runs in one task at a time, so the two
// counters are two functions.
func countA(n uint16) {
	for i := uint16(0); i < n; i++ {
		counts[0]++
		sys.Sei() // total belongs to both tasks
		total++
		sys.Cli()
	}
	done[0] = true
}

func countB(n uint16, step byte) {
	for i := uint16(0); i < n; i++ {
		counts[1] += uint16(step)
		sys.Sei()
		total += uint16(step)
		sys.Cli()
	}
	done[1] = true
}

func main() {
	go countA(3000)
	go countB(2000, 2)
	var spins uint16
	for !done[0] || !done[1] {
		spins++ // main runs too
	}
	println(counts[0], counts[1], total, spins) // 3000 4000 7000 ...
}
```

How it works:

* A goroutine is a **task with its own part of the 6510 stack**, 64 bytes
  (`$0100-$01BF` holds three of them; the main program keeps the rest).
  The frames of the functions are static (see [Static frames](#static-frames)),
  so a task needs no other memory.
* There are **three goroutines besides `main`**. A fourth `go` while three
  are running calls the function like a normal call: the caller goes on
  when it returns.
* The **timer interrupt** switches to the next task, round-robin, 60 times
  a second. While handlers of `c64/irq` are installed the timer is off,
  and the switch happens once per frame, after the last raster handler.
* A switch saves A, X, Y, the runtime's zero-page registers `$02-$15` and
  the pointers `$F9-$FE` on the stack of the task: 32 bytes with the
  return address. About 30 bytes are left for the calls of the goroutine
  and for the KERNAL's interrupt routine, so keep its calls shallow.
* When the function returns, its task is free for the next `go`.
* When `main` returns, the program ends and returns to BASIC, whatever
  the goroutines are doing (as in Go).

The rules:

1. **No channels, no `select`, no `sync`.** Tasks share data through
   package variables. A flag in a `bool` or a `byte` is read and written
   in one instruction and needs no protection.
2. **Protect compound updates.** `total += 2` on a 16-bit variable is
   several instructions; a switch in the middle loses an update if the
   other task writes the same variable. Put such code between `sys.Sei()`
   and `sys.Cli()`, or use `sys.DisableInterrupts()` and
   `sys.RestoreInterrupts(state)` where interrupts may be off already.
3. **A function must not run in two tasks at the same time.** Its frame
   exists once. `go worker(1); go worker(2)` with the same function is
   wrong: write two functions, as above. The same holds for every
   function a goroutine calls. The compiler warns when a goroutine shares
   functions with `main`:

   ```
   warning: main__worker is used as a function value or goroutine and
   shares main__draw with the main program; if it runs in an interrupt or
   as a goroutine, the static frames of these functions can be overwritten
   (call them with interrupts disabled, sys.Sei/sys.Cli, or from one side
   only)
   ```

   It does not compare two goroutines with each other.
4. **KERNAL calls are not reentrant.** Printing (`print`, `c64/text`) and
   disk access (`c64/dos`) belong in one task. Most library functions
   written in assembly use the runtime's registers, which are saved per
   task, but several keep state in memory (`c64/gfx`, `c64/g3d`,
   `c64/conv`, `c64/dos`): use each of those packages from one task.
5. **`go` needs a function written in Go**, called directly: `go f(x)`,
   `go v.Method()`, or `go fn()` for a `func()` value. Builtins
   (`go println(1)`) and assembly functions are compile errors.
6. A goroutine that waits should wait on a variable in a loop, as `main`
   does above. There is no `runtime.Gosched` and no sleeping: a waiting
   task uses its time slice.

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

Text from outside (a file written on a PC, a network) is ASCII:
`text.Petscii` converts a character. `c64/uci` and `c64/wic64` convert the
`string` parameters they send from PETSCII to ASCII (see those packages).

---

## 5. Memory and the runtime

### Memory map

| Address | Contents |
|---|---|
| `$0002-$0015` | runtime registers (`rt_a`, `rt_b`, `rt_r`, `rt_n`, `rt_t`, `rt_jvec`) |
| `$0016-$008F` | variables marked `//c64:zp`, then the frames of functions, then argument blocks of assembly functions and small package variables |
| `$00F9-$00FE` | pointer registers `zp_ptr2`, `zp_ptr0`, `zp_ptr1` |
| `$0100-$01BF` | the stacks of the goroutines (three parts of 64 bytes), in a program that uses `go` |
| `$0801` | BASIC line `10 SYS 2061` |
| `$080D` | start and exit code, the runtime routines the program uses, your code, constant data |
| after the data | **BSS** (not stored in the file): package variables that start as zero, frames that did not fit into the zero page, static buffers |
| `$4000-$7FFF` | VIC bank 1, used by `c64/gfx` (see [c64/gfx](#c64gfx--bitmap-and-character-set-graphics)) |
| `$8000`, `$A000` | second colour matrix and bitmap of `gfx.DoubleBuffer` |
| `$9600-$9FFF` | tables of `c64/g3d` |
| `$A000-$FFFF` | BASIC ROM, I/O, KERNAL ROM |

The assembler stops with an error if the program and its BSS do not fit
below `$A000`, or overlap a `//c64:at` variable or embedded data placed in
that range (for example the `gfx` colour matrix at `$4000`):

```
error: assert failed: c64_go: program overlaps matrix at $4000
```

### Start and exit

The start and exit code is generated for each program and contains only
what that program needs. At start it saves, and at the end (when `main`
returns, or with `sys.Exit()` or a panic) it restores:

| What | Saved and restored if |
|---|---|
| the part of `$02-$8F` that the program uses | it uses any of it |
| the stack pointer | `sys.Exit`, `panic` or goroutines can be reached |
| the IRQ vector `$0314/$0315` (and `$D01A`, the CIA timer) | the program names `$0314`, `$0315` or `$D01A` (`c64/irq` does), or uses goroutines |
| the VIC registers `$D011`, `$D016`, `$D018`, `$D015` and `$DD00` | the program names one of them, or uses `mem.Poke` |
| the SID (silenced at the end) | the program names a SID register |
| the CPU port `$01` | the program writes it |

Then the start code clears the variables that start as zero, runs the
package initializers (in import order) and calls `main`.

A program that needs none of this has none of it: `examples/border` (one
store to `$D020`) is 24 bytes, BASIC line included.

**Limitation:** the compiler looks at the addresses the program names. A
register that is only changed through a computed pointer
(`*(*byte)(unsafe.Pointer(p))` with `p` from a calculation, or
`mem.Bytes(...)`) is not detected, and then not restored. Save and
restore such a register yourself: read it into a variable at the start
and write it back before the program ends.

### The runtime

The runtime (`src/runtime.rat`) has the routines that are too long to
generate in place: 8-, 16- and 32-bit multiply and divide, memory copy
and clear, string compare, `print`/`println`, panic, the task switch of
the goroutines. Only the routines a program refers to are included.

### Package variables

Package variables whose initializers are constant (numbers, strings,
composite literals of constants, addresses of other variables) are not
initialized by code: they are stored in the program file with their
values. `var notes = [96]uint16{...}` costs 192 bytes of data and no code.

Package variables that start as zero are not in the program file at all.
They are in the BSS and are cleared at start (when a program has fewer
than 16 bytes of them, they stay in the file as zero bytes, which is
shorter than the loop). `var buffer [4000]byte` costs no bytes on disk.

### Static frames

The 6502 has a 256-byte stack, which is too small for Go's local
variables. c64_go gives every function a **frame at a fixed address**
instead. The frame holds the function's parameters, its local variables
and its temporary values.

**Calls.** Up to three bytes of arguments travel in the registers A, X
and Y, and up to three bytes of results come back in them. A function
with more argument bytes gets all of them written into its frame by the
caller; more than three result bytes are read from the callee's frame.

**Overlay.** The frames are laid out along the call graph: the frame of a
function starts where the frames of all its callers end. Functions that
are never active at the same time share memory, so the memory a program
needs for frames is that of its deepest chain of calls, not the sum of
all functions.

**Zero page.** The frames start in the zero page (`$16-$8F`, after the
`//c64:zp` variables) and stay there as far as it has room; the rest goes
after the program. What is left of the zero page is given to the
argument blocks of assembly functions and to small package variables that
start as zero, the most used first.

**Memory of its own.** Three kinds of local variables do not live in the
overlaid frame but in static memory that belongs to them alone: arrays
larger than 4 bytes, structs larger than 8 bytes, and variables whose
address is taken with `&` or by slicing. A pointer to them stays valid
after the function returns (but the next call of the function uses the
same memory again).

Two rules follow from static frames:

1. **No recursion.** A function that calls itself, directly or through
   others, would overwrite its own frame. c64_go refuses to compile it.
2. **No sharing between the main program, interrupts and goroutines.** If
   a function runs in the main program and is interrupted by a handler
   or a goroutine that calls the same function, the frame is
   overwritten. Functions that are used as function values (interrupt
   handlers), called from assembly, or started with `go` therefore get
   their frames after all others, outside the overlay, because they can
   interrupt anything. For the functions they call, c64_go warns:

```
warning: main__onRaster is used as a function value or goroutine and
shares sprite__Move with the main program; if it runs in an interrupt or
as a goroutine, the static frames of these functions can be overwritten
(call them with interrupts disabled, sys.Sei/sys.Cli, or from one side
only)
```

Assembly functions with up to three bytes of arguments and results have
no memory of their own and are safe to call from both sides, as long as
they do not keep state in package variables.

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

A placed variable also reserves its memory: the assembler checks that the
program ends below it. `c64/gfx` places its bitmap and `c64/g3d` its
tables this way.

### `//c64:zp` — zero page

```go
//c64:zp
var frame byte

//c64:zp
var ptr *byte
```

Zero-page variables are faster and smaller to access, and memory behind a
pointer in the zero page is addressed directly (`lda (main__ptr),y`). The
zero page has 122 bytes (`$16-$8F`) for these variables and the frames of
functions together; the `//c64:zp` variables come first. Ordinary
variables are placed there automatically when room is left, so the
directive is for variables that must be there: pointers that assembly
uses, counters of inner loops.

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
and `c64_go`, so `fast_c64.go` is used and `fast_host.go` is not. All
`.rat` files in the directory of a package belong to it.

### Calling convention

Compiled functions and assembly functions are called the same way:

| | |
|---|---|
| Label | `pkg__Name`, methods `pkg__Type__Method` (`pkg` is the package name) |
| Arguments | the argument bytes in order (low byte first). Up to 3 bytes: in **A, X, Y**. More: all bytes in the memory block `pkg__Name__args` |
| Results | up to 3 bytes in **A, X, Y**; more in `pkg__Name__res` |
| Free registers | A, X, Y, flags, `rt_a`, `rt_b`, `rt_r`, `rt_n`, `rt_t`, `zp_ptr0`, `zp_ptr1`, `zp_ptr2` |
| Must keep | the stack pointer and all other memory |

(A compiled function with more than three argument bytes has them in its
frame instead of an `__args` block; that only matters when you read the
generated code.)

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

### Memory for assembly

| Name | Address | |
|---|---|---|
| `rt_a`, `rt_b`, `rt_r`, `rt_t` | `$02`, `$06`, `$0A`, `$10` | 4 bytes each: operands and results of the runtime, free as scratch between calls |
| `rt_n` | `$0E` | 2 bytes: a count |
| `rt_jvec` | `$14` | 2 bytes: vector for indirect calls |
| `zp_ptr0`, `zp_ptr1`, `zp_ptr2` | `$FB`, `$FD`, `$F9` | pointers for `(zp),y` |

These do not survive a call of a Go function or of the runtime. The
dispatcher of `c64/irq` and the task switch of the goroutines save all of
them, so assembly that uses only these may run in an interrupt handler
and in a goroutine.

**Do not use `$16-$8F` by address.** The frames of the compiled functions
live there, at places the compiler chooses for each program. Assembly
that needs memory of its own declares it in Go and uses the label:

```go
//c64:zp
var wt [8]byte      // gfx__wt in the assembly, in the zero page

var mode byte       // gfx__mode, wherever the compiler puts it
```

The assembly can use all Go variables of its package by label
(`irq__handlers`, `irq__count`, ...) and the runtime routines
(`rt_memcpy`, `rt_mul16`, ...). It can also call the Go functions of its
package: a Go function whose label appears in the assembly is kept in the
program and gets its frame outside the overlay, because the compiler
cannot know when it is called.

### Sections: only what is used

A `.rat` file can be divided into sections by lines that start with
`;;;`. The compiler then includes only the sections a program needs:

```
; c64_go c64/sys          <- the text before the first ;;; line: always included
;;;
sys__Sei:
        sei
        rts

;;;
sys__Cli:
        cli
        rts

;;;
; A/X = address, Y = value for A
sys__Jsr:
        sta rt_jvec
        stx rt_jvec+1
        tya
        jmp (rt_jvec)
```

The rules:

* The text before the first `;;;` line is always included. Put shared
  equates there.
* Each later section is included only if the program refers to a name
  that the section defines: a label, or a `name = value` line. The
  reference can come from the compiled code or from another included
  section, so a section pulls in the sections it needs.
* Names are matched as whole words.
* Code must not fall from one section into the next: end each section
  with `rts` or `jmp`, because the next one may be missing.
* `.ifdef` blocks must be balanced within a section.
* A `.rat` file without a `;;;` line is included whole, as before, when
  any function of its package is used.

The runtime (`src/runtime.rat`) is written the same way, which is how a
program gets only the routines it calls.

The library uses one more pattern for features that cost code. A small
package has an empty assembly function `Use` and a `.rat` file that
defines a name (`GFX_CIRCLE = 1`); the assembly of the main package tests
the name with `.ifdef`. `gfx.Circle` calls `gfxcircle.Use()`, so only a
program that calls `gfx.Circle` contains the circle code.
`c64/gfx/unclipped` and `c64/g3d/fastlines` are public packages of this
kind.

---

## 8. Library reference

Import path prefix: `github.com/guidobonerz/c64_go/`.

| Package | For |
|---|---|
| [`c64/hw`](#c64hw--hardware-registers) | hardware registers |
| [`c64/kernal`](#c64kernal--kernal-rom) | KERNAL ROM |
| [`c64/text`](#c64text--the-character-screen) | the character screen |
| [`c64/conv`](#c64conv--numbers-as-text) | numbers as text |
| [`c64/ui`](#c64ui--boxes-on-the-text-screen) | boxes on the text screen |
| [`c64/sprite`](#c64sprite--hardware-sprites) | hardware sprites |
| [`c64/gfx`](#c64gfx--bitmap-and-character-set-graphics) | bitmap and character-set graphics |
| [`c64/g3d`](#c64g3d--bodies-in-three-dimensions) | bodies in three dimensions |
| [`c64/sound`](#c64sound--the-sid) | the SID |
| [`c64/irq`](#c64irq--raster-interrupts) | raster interrupts |
| [`c64/input`](#c64input--joystick-and-keyboard) | joystick and keyboard |
| [`c64/dos`](#c64dos--disk-drives) | disk drives |
| [`c64/mem`](#c64mem--raw-memory) | raw memory |
| [`c64/sys`](#c64sys--program-control) | program control |
| [`c64/sd2iec`](#c64sd2iec--sd2iec-drives) | extension hardware: SD2IEC |
| [`c64/uci`](#c64uci--ultimate-command-interface) | extension hardware: Ultimate command interface |
| [`c64/wic64`](#c64wic64--wifi-module) | extension hardware: WiC64 |
| [`c64/uaudio`](#c64uaudio--ultimate-audio-sampler) | extension hardware: Ultimate Audio |

A program contains only what it calls: importing a package costs nothing
by itself.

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
| `VIC` (`$D000`) | `Sprite[8]{X,Y}`, `SpriteXMSB`, `Control1`, `Raster`, `LightPenX`, `LightPenY`, `SpriteEnable`, `Control2`, `SpriteExpandY`, `Memory`, `IRQStatus`, `IRQEnable`, `SpritePriority`, `SpriteMulticolor`, `SpriteExpandX`, `SpriteCollision`, `SpriteBgCollision`, `Border`, `Background[4]`, `SpriteMC[2]`, `SpriteColor[8]` |
| `SID` (`$D400`) | `Voice[3]{Freq, Pulse, Control, AD, SR}`, `Cutoff`, `Resonance`, `ModeVolume`, `PotX`, `PotY`, `Osc3`, `Env3` |
| `CIA1` (`$DC00`), `CIA2` (`$DD00`) | `PRA`, `PRB`, `DDRA`, `DDRB`, `TimerA`, `TimerB`, `TOD10th`, `TODSec`, `TODMin`, `TODHour`, `SDR`, `ICR`, `CRA`, `CRB` |
| `Screen`, `ColorRAM`, `SpritePointers`, `CPUPort` | `$0400`, `$D800`, `$07F8`, `$01` |
| `AllROMs`, `NoBASIC`, `IOOnly` | values for `CPUPort`: `$37`, `$36`, `$35` |
| Colours | `Black`, `White`, `Red`, `Cyan`, `Purple`, `Green`, `Blue`, `Yellow`, `Orange`, `Brown`, `LightRed`, `DarkGrey`, `Grey`, `LightGreen`, `LightBlue`, `LightGrey` |

| Function | |
|---|---|
| `RasterLine() uint16` | the raster line of the beam (0-311 on PAL): `$D012` and bit 7 of `$D011` |
| `WaitRaster(line byte)` | busy-wait until the beam reaches `line` (0-255) in the next frame |
| `WaitFrame()` | wait for the bottom of the visible screen (line 251), so that changes made afterwards do not tear |
| `SetVICBank(bank)` | the 16K bank of the VIC (0: `$0000`, 1: `$4000`, 2: `$8000`, 3: `$C000`) |
| `SetScreen(screen, charset)` | screen (0-15, units of 1K) and character set or bitmap (0-7, units of 2K) inside the bank |
| `BankOutBASIC()` | make `$A000-$BFFF` RAM |

`WaitRaster` does not compare for equality. It waits for the beam to be
above the line, then for it to be at or below it, or for the next frame
to start. So it cannot miss the line when an interrupt handler or a
goroutine takes the processor away for longer than a raster line.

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
| `Scnkey()`, `Stop() bool` | `$FF9F`, `$FFE1` | keyboard scan, RUN/STOP |
| `Plot(row, col)`, `Cursor() (row, col)` | `$FFF0` | cursor |
| `Setlfs(lfn, dev, sa)`, `Setnam(name)` | `$FFBA`, `$FFBD` | file parameters |
| `Open() err`, `Close(lfn)` | `$FFC0`, `$FFC3` | files |
| `Chkin(lfn) err`, `Chkout(lfn) err`, `Clrchn()`, `Clall()` | `$FFC6`, `$FFC9`, `$FFCC`, `$FFE7` | channels |
| `Readst() byte` | `$FFB7` | I/O status |
| `Load(verify, addr) (err, end)`, `Save(start, end) err` | `$FFD5`, `$FFD8` | load/save memory |
| `Rdtim() (lo, mid, hi)`, `Settim(lo, mid, hi)` | `$FFDE`, `$FFDB` | jiffy clock |
| `Jiffies() uint16` | | the low 16 bits of the clock; leaves the interrupt flag as it is |
| `Print(s)` | | `Chrout` for each byte |

Routines that report errors with the carry flag return the error code
(0 = ok).

Control codes for `Chrout`: `Return`, `Clear`, `Home`, `Up`, `Down`,
`Left`, `Right`, `RevOn`, `RevOff`, `Lowercase`, `Uppercase`, `Delete`,
`ColorBlack`, `ColorWhite`, `ColorRed`, `ColorGreen`, `ColorBlue`.

Error codes: `ErrTooManyFiles` (1), `ErrFileOpen` (2), `ErrFileNotOpen`
(3), `ErrFileNotFound` (4), `ErrDeviceMissing` (5), `ErrNotInput` (6),
`ErrNotOutput` (7), `ErrNoName` (8), `ErrIllegalDevice` (9).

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

String literals are PETSCII already, so `Print` sends them as they are
and `PutString` only turns PETSCII into screen codes. The routines that
write into the screen and colour memory are assembly.

| Function | |
|---|---|
| `Print(s)`, `Println(s)` | at the cursor, through the KERNAL |
| `PrintBytes(b []byte)` | PETSCII bytes at the cursor, for example a file name read from disk |
| `PrintUint(n uint16)`, `PrintInt(n int16)`, `PrintHex(n uint16)` | decimal; four hex digits (more formats: `c64/conv`) |
| `Clear()`, `Locate(col, row)` | clear the screen and home the cursor; move the cursor |
| `SetColor(c)`, `Colors(border, background)` | colour of the text printed from now on; border and background |
| `Lowercase()`, `Uppercase()`, `IsLowercase() bool` | switch the ROM character set; which one is selected |
| `PutChar(col, row, code, color)` | a screen code and its colour, direct |
| `PutString(col, row, s, color)` | a PETSCII string, direct, cursor unchanged |
| `PutCodes(col, row, codes []byte, color)` | screen codes, direct: `PutString` without the conversion |
| `ScreenCode(c byte) byte` | PETSCII to screen code |
| `ScreenCodes(dst []byte, s string) byte` | convert a string once, for `PutCodes`; returns the number of bytes |
| `Petscii(c byte) byte` | an ASCII character (from a file or a network) to PETSCII for the current character set |
| `Fill(code, color)`, `FillRect(col, row, w, h, code, color)` | fill the screen or a rectangle |
| `ScrollUp(fill, color)` | move the screen up one line and fill the last line |
| `Offset(col, row) uint16` | the screen offset of a position |
| `SetScreenAddr(addr)`, `ScreenAddr` | point the VIC, this package and the KERNAL at another screen (a multiple of `$400` in the VIC bank) |
| `SetCharset(addr)` | select the character set at `addr` (a multiple of `$800` in the VIC bank) |
| `CopyCharROM(dst, lowercase bool)` | copy a ROM character set (2048 bytes) to RAM; interrupts are off while it copies |
| `DefineChar(charset, code, rows *[8]byte)` | copy the 8 bytes of one character into a character set |

Constants: `Width` (40), `Height` (25).

```go
var codes [5]byte
n := text.ScreenCodes(codes[:], "SCORE")    // once
text.PutCodes(0, 0, codes[:n], hw.White)    // every frame
```

### c64/conv — numbers as text

`print` and `println` write plain decimal numbers. This package has what
they lack: padding to a width, hexadecimal and binary. The digits are
made in assembly without division.

```go
print("ADDR $", conv.Hex16(0xd020), " SCORE ", conv.DecPad(score, 6, '0'))
text.PutString(30, 0, conv.Dec(lives), hw.White)
```

| Function | Result |
|---|---|
| `Dec(n uint32) string` | decimal, 1 to 10 digits |
| `Int(n int32) string` | decimal with a minus sign if negative |
| `DecPad(n uint32, width, pad byte) string` | decimal, filled on the left with `pad` (`' '` or `'0'`) to `width` characters (up to 16); a longer number is not cut off |
| `Hex8(v byte)`, `Hex16(v uint16)`, `Hex32(v uint32) string` | 2, 4, 8 hex digits |
| `Bin8(v byte)`, `Bin16(v uint16) string` | 8, 16 binary digits |
| `PrintDecPad(n, width, pad)`, `PrintHex8(v)`, `PrintHex16(v)`, `PrintHex32(v)`, `PrintBin8(v)`, `PrintBin16(v)` | the same, printed at the cursor |

The functions that return a string return a view of **one buffer of the
package**: use (print, copy) the text before the next call of a function
of this package. For a text made of several pieces there is `Buf`:

| `Buf` (40 bytes, `BufSize`) | |
|---|---|
| `Reset()`, `Len() byte` | empty it; number of bytes |
| `Bytes() []byte`, `String() string` | the text (the memory of the buffer, not a copy) |
| `Byte(c)`, `Str(s)` | add a character, a string |
| `Dec(n)`, `Int(n)`, `DecPad(n, width, pad)`, `Hex8(v)`, `Hex16(v)`, `Hex32(v)`, `Bin8(v)`, `Bin16(v)` | add a number |

The zero value of a `Buf` is an empty buffer; what does not fit is
dropped.

```go
var b conv.Buf
b.Str("X=")
b.Int(int32(x))
text.PutString(0, 24, b.String(), hw.White)
```

### c64/ui — boxes on the text screen

Boxes made of the PETSCII line characters, with square or round corners,
optionally with a title in the top line and a cleared inside.

```go
ui.Frame(2, 2, 20, 8, ui.Round, hw.White)
ui.TitledPanel(10, 6, 24, 10, ui.Square, hw.Yellow, " OPTIONS ")
```

| Function | |
|---|---|
| `Frame(col, row, w, h, border, color)` | the lines of a box; what is inside stays |
| `Panel(col, row, w, h, border, color)` | a box with its inside cleared (spaces in the colour of the box), for a window on top of other text |
| `TitledFrame(col, row, w, h, border, color, title)` | `Frame` with a title in the top line, from the third column |
| `TitledPanel(col, row, w, h, border, color, title)` | `Panel` with a title |

`border` is `ui.Square` or `ui.Round`. Positions are in characters: column
0-39, row 0-24. A box is `w` columns wide and `h` rows high, lines
included, so the inside is `w-2` by `h-2`. A box that is smaller than
2 x 2 or does not fit on the screen is not drawn. A title longer than
`w-4` is cut off; put spaces around the text for a gap in the line.

The boxes are written straight into the screen and colour memory (the
screen that `c64/text` uses); the cursor does not move. Round corners need
the upper case / graphics character set (the default): after
`text.Lowercase()` they show as letters.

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

A sprite image is 63 bytes (24 x 21 pixels, or 12 x 21 in multicolour) in
a 64-byte block inside the VIC bank; block `n` is at address `n*64`.

| Function | |
|---|---|
| `Load(block, data []byte)` | copy up to 64 bytes to `block*64` (VIC bank 0) |
| `SetImage(n, block)` | the image block of sprite `n` |
| `PointerAddr` | the address of the sprite pointers: screen + `$3F8` (`$07F8`); change it when the screen moves |
| `Show(n)`, `Hide(n)`, `HideAll()` | |
| `Move(n, x uint16, y byte)` | position with the 9th X bit; the visible screen starts at 24, 50 |
| `X(n) uint16`, `Y(n) byte` | read the position |
| `SetColor(n, color)` | |
| `SetMulticolor(n, on)`, `SharedColors(c1, c2)` | multicolour and the two colours all multicolour sprites share |
| `Expand(n, x, y bool)` | double the width and/or height |
| `Behind(n, on)` | behind (true) or in front of the background |
| `Collisions() byte`, `BgCollisions() byte` | collision bits (cleared when read) |
| `Hit(mask, n) bool` | whether sprite `n` is set in a collision mask |

### c64/gfx — bitmap and character-set graphics

Four screens, one set of drawing functions:

| Mode function | Screen | Pixels | Pens |
|---|---|---|---|
| `Hires(fg, bg)` | hires bitmap | 320 x 200 | 0 clears, 1 sets |
| `Multicolor(bg, c1, c2, c3)` | multicolour bitmap | 160 x 200 | 0 = `bg`, 1-3 = `c1`-`c3` |
| `HiresChars(fg, bg)` | hires character set of 16 x 16 characters | 128 x 128 | 0, 1 |
| `MulticolorChars(bg, c1, c2, c3)` | multicolour character set of 16 x 16 characters | 64 x 128 | 0-3 (`c3` 0-7) |

```go
gfx.Hires(hw.White, hw.Black)
gfx.Line(0, 0, 319, 199)
gfx.Circle(160, 100, 50)
gfx.Pen = 0                        // erase
gfx.Plot(160, 100)
gfx.Text()                         // back to the text screen
```

Call one of the mode functions before drawing: it switches the VIC and
clears the screen, and the drawing functions belong to the mode that was
switched to last.

| Function | |
|---|---|
| `Text()` | back to the text screen at `$0400` |
| `Clear()` | clear the bitmap or the character set (with `DoubleBuffer`: the hidden one) |
| `Width() int16`, `Height() int16` | size of the screen that is drawn into, in pixels of the mode |
| `Pen` | what is drawn with: 1 sets and 0 clears pixels (hires); 0-3 in multicolour |
| `Plot(x, y int16)` | a pixel |
| `Point(x uint16, y byte) bool` | whether a pixel is set (multicolour: not of pen 0); false outside the screen |
| `Line(x0, y0, x1, y1 int16)` | a line (Bresenham), both ends included; horizontal and vertical lines are the fastest |
| `FLine(x0, y0, x1, y1 int16)` | the same line, the fast way: a flat line is stored in horizontal runs, whole bytes at a time, about three times as fast, for some 300 bytes of code |
| `HLine(x0, x1, y int16)` | a horizontal line, whole bytes at a time |
| `VLine(x, y0, y1 int16)` | a vertical line |
| `Rect(x, y, w, h int16)`, `FillRect(x, y, w, h int16)` | outline, filled rectangle (nothing if `w` or `h` is not positive) |
| `Circle(cx, cy, r int16)` | a circle (midpoint algorithm) |
| `SetColors(fg, bg)` | the colours of all cells of the hires bitmap |
| `SetCellColors(col, row, fg, bg)` | the hires colours of one 8 x 8 cell (col 0-39, row 0-24) |
| `ShowKoala(pic []byte) bool` | show a Koala Painter picture (the `.kla` file with its load address, 10003 bytes) in multicolour; false if it is too short |
| `DoubleBuffer()`, `Flip()`, `SingleBuffer()` | double buffering, see below |

**Only what is used.** The drawing is assembly, one set of routines for
hires and one for multicolour. A program contains only the routines of
the modes it switches to (`Hires`, `Multicolor`, `HiresChars`,
`MulticolorChars`, `ShowKoala`), the code for circles only if it calls
`Circle`, and the code for `FLine` and double buffering only if it calls
`FLine` and `DoubleBuffer`.

**Memory layout.** The bitmap modes use VIC bank 1. The program and its
variables must stay below `$4000`; the compiler checks that.

| Address | Constant | Contents |
|---|---|---|
| `$4000` | `MatrixAddr` | colour matrix of the bitmap; screen of the character-set modes |
| `$4800` | `CharsetAddr` | the character set that `HiresChars` and `MulticolorChars` draw into |
| `$5000` | `Charset2Addr` | the second character set of `DoubleBuffer` |
| `$6000` | `BitmapAddr` | the bitmap (the load address of Koala pictures) |
| `$8000` | `Matrix2Addr` | colour matrix of the second bitmap (VIC bank 2) |
| `$A000` | `Bitmap2Addr` | the second bitmap of `DoubleBuffer`, RAM under the BASIC ROM |

**Character sets.** `HiresChars` and `MulticolorChars` draw into a
character set instead of a bitmap: 256 characters in a square of 16 x 16
in the middle of the text screen (columns 12-27, rows 4-19: `CharsCol`,
`CharsRow`). Everything else is the same: the drawing functions,
`DoubleBuffer` and `c64/g3d`. The picture is smaller, and so is everything
that is done with it: clearing it is 2048 bytes instead of 8000. The
other cells of the screen show characters of the square too, in the
background colour; in multicolour that hides them only for a background
colour of 0-7.

**Double buffering.** `DoubleBuffer()` gives a second bitmap (or
character set): everything is drawn into the one that is not on the
screen, and `Flip()` shows it. A moving picture is then never seen half
drawn. Call `DoubleBuffer` once, after the mode function; `SingleBuffer`,
`Text` or the next mode function end it.

```go
gfx.Hires(hw.White, hw.Black)
gfx.DoubleBuffer()
for {
	gfx.Clear()
	gfx.Line(0, 0, x, 199)
	hw.WaitFrame()
	gfx.Flip()
}
```

The second bitmap is under the BASIC ROM, which is switched off until the
double buffering ends (the KERNAL stays). Sprites need their pointers in
both matrices (`$43F8`, `$83F8`). The two bitmaps take turns, so the
hidden one holds the picture before the last: clear it for every picture
(`Clear`, five frames for a bitmap), or keep what was drawn into each of
the two and take that away again (`examples/cube3d`). `Flip` is one store
to a register; call it after `hw.WaitFrame` for a change between two
frames.

**Clipping.** The drawing functions leave out what is outside the screen:
a line may start at (-50, 100). A program that never draws outside can
switch the checks off for the whole program:

```go
import "github.com/guidobonerz/c64_go/c64/gfx/unclipped"

func main() {
	unclipped.Use()
	gfx.Hires(hw.White, hw.Black)
```

Drawing is then faster (most for pixels and circles) and the program some
300 bytes smaller, but every pixel must be on the screen: one outside is
written to other memory, which can destroy the program. It is the call
that counts, not when it runs: a program that contains a call of
`unclipped.Use` is assembled without the checks.

**Interrupts.** The routines use the registers of the runtime and a few
zero-page bytes of their own, which the dispatcher of `c64/irq` does not
save: do not draw in an interrupt handler (or a goroutine) while the main
program draws.

### c64/g3d — bodies in three dimensions

Corners, edges and faces, turned by a rotation matrix and drawn on the
screens of `c64/gfx` without the edges that are hidden.

```go
var points [8]g3d.Point
var seen [6]byte
var view = g3d.View{Points: points[:], Seen: seen[:]}

gfx.Hires(hw.White, hw.Black)
var m g3d.Matrix
m.SetRotation(20, 40, 0)                 // angles: 256 is a full turn
view.Project(&g3d.Cube, &m, 160, 100)    // the corners on the screen
view.Draw(&g3d.Cube)                     // the edges that are seen
```

| Type | |
|---|---|
| `Matrix` (`[9]int8`) | a rotation: three rows of three numbers, 127 is 1.0 |
| `Shape` | a body: `Vertices [][3]int8`, `Faces [][3]byte`, `Edges [][4]byte`; up to 64 corners, 127 faces, 255 edges |
| `View` | a body as it is seen: `Points []Point` (the corners on the screen) and `Seen []byte` (1 for each face that shows its front) |
| `Point` | a corner on the screen: `X, Y int16` |

| Function | |
|---|---|
| `Sin(angle byte) int8`, `Cos(angle byte) int8` | 127 times the sine or cosine; 256 is a full turn |
| `Rotation(ax, ay, az byte) Matrix` | the rotation by `ax` about the x axis, then `ay` about y, then `az` about z |
| `(*Matrix).SetRotation(ax, ay, az)` | the same in place, without copying a matrix |
| `(*Matrix).TurnX(angle)`, `TurnY(angle)`, `TurnZ(angle)` | add a turn about an axis |
| `(*Matrix).Apply(v [3]int8) [3]int8` | a corner, turned |
| `(*View).Project(s *Shape, m *Matrix, cx, cy int16)` | turn the corners of `s`, put them on the screen around (`cx`, `cy`), find the faces that are seen (parallel projection) |
| `(*View).ProjectPerspective(s, m, cx, cy, depth byte)` | `Project` with a vanishing point; `depth` 0-127 says how strong |
| `(*View).Draw(s *Shape)` | draw the edges that are seen, with `gfx.Pen` |
| `(*View).IsSeen(face byte) bool` | whether a face showed its front in the last `Project` |
| `Identity`, `Cube`, `Pyramid`, `NoFace` | the matrix that changes nothing; two ready shapes; the face number of an edge without a face |

**The numbers.** Everything is a signed byte. A corner has the
coordinates x (to the right), y (up) and z (towards the viewer), each
-127 to 127, and must not be further than 120 from the origin. `Project`
is a parallel projection: a corner lands x to the right of the centre and
y above it, one pixel for each unit, whatever its depth. With
`ProjectPerspective` the viewer is `256 * 128 / depth` units in front of
the origin (256 for 127, 512 for 64); what is at the origin keeps its
size, and the nearest corners are drawn up to twice as far from the
centre. The picture of a body must stay less than 256 pixels wide and
high.

Make a new matrix from the angles for every picture: one that is turned
on and on collects the rounding of every step.

**A shape of your own.** For each face, name three of its corners,
counter-clockwise when one looks at the face from outside the body. For
each edge, name its two corners and the two faces it belongs to (`NoFace`
where there is none). A face is seen when its front points to the viewer,
and an edge is drawn when one of its faces is seen. That removes exactly
the hidden edges of a convex body (a cube, a pyramid, a prism). A body
with dents shows the edges of all faces that point to the viewer, also
where another part is in front of them. An edge without faces is always
drawn: a shape with no faces is a wire model. `examples/icosahedron`
defines a body of 20 triangles.

**Moving pictures.** Clearing the bitmap takes five frames. To move a
body, draw it again with `gfx.Pen = 0` from the `View` it was drawn with,
then project and draw the next view. With pen 0, `Draw` clears the whole
bytes of the bitmap that the edges run through, which is fast, but pixels
of other things within the same eight are gone too: take all bodies away
first, then draw them all. In the multicolour modes the corners are still
in hires pixels (a body around x = 160 is in the middle of the bitmap),
and taking away draws the lines with pen 0, pixel by pixel.

**Memory.** A table of squares, a work area for the corners and a table
for the perspective take 2.5 KB of RAM at `$9600-$9FFF`, filled when the
first function of the package runs. The program must end below it (the
compiler checks). Do not call this package from an interrupt handler or
a goroutine while the main program is in it.

**Faster lines.** A program that calls `fastlines.Use()` (package
`c64/g3d/fastlines`) draws the flat lines of the edges on the hires
screens with a piece of code for each bit of a byte: 29 cycles a pixel in
place of 38, for 180 bytes more in the program. As with
`unclipped.Use`, it is the call that counts, not when it runs.

### c64/sound — the SID

```go
sound.Reset()
sound.Volume(15)
sound.ADSR(0, 0, 9, 0, 0)          // voice, attack, decay, sustain, release
sound.NoteOn(0, sound.C4, sound.Triangle)
sound.NoteOff(0)
sound.Tone(1, sound.FreqA4, sound.Pulse)
```

Voices are numbered 0-2. The SID registers are write-only, so the package
keeps copies of the control and volume registers.

| Function | |
|---|---|
| `Reset()` | silence the SID |
| `Volume(v)` | main volume (0-15) |
| `ADSR(voice, attack, decay, sustain, release)` | the envelope of a voice (each 0-15) |
| `Freq(voice, f uint16)`, `PulseWidth(voice, w uint16)` | frequency register; pulse width (0-4095) |
| `Play(voice, wave)` | start a voice with a waveform at its current frequency |
| `Tone(voice, freq uint16, wave)` | play a frequency with a waveform |
| `NoteOn(voice, note, wave)` | play a note (0-95): `Tone` with `NoteFreq(note)` |
| `NoteOff(voice)` | start the release |
| `NoteFreq(note) uint16` | PAL frequency of a note, 0 = C0 ... 95 = B7 |
| `Pitch(octave, semitone) byte` | the note number: `octave*12 + semitone` |
| `Filter(cutoff uint16, resonance, voices, mode)` | cutoff 0-2047, resonance 0-15, `FilterVoice1\|...`, `LowPass`/`BandPass`/`HighPass` |
| `Tune.Start(song)`, `Tune.Stop()` | play a PSID tune from a raster interrupt (fields `Init`, `Play`, `Songs`, `StartSong`) |

Waveforms: `Triangle`, `Sawtooth`, `Pulse`, `Noise`; control bits `Gate`,
`Sync`, `Ring`, `Test`; filter: `LowPass`, `BandPass`, `HighPass`,
`Voice3Off`, `FilterVoice1`, `FilterVoice2`, `FilterVoice3`.

Notes: `C0`...`B0` and `C3`...`C5` (with sharps `Cs4`, `Ds4`, ...).
Frequencies: `FreqC3`...`FreqC5` (`FreqCs4`, ...).

`NoteOn` looks the frequency up in a table of all 96 notes (192 bytes). A
program that knows its notes when it is written can use `Tone` with the
`Freq` constants and does without the table.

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
| `Add(line byte, f func())` | install `f` at a raster line (0-255); up to 8 handlers (`MaxHandlers`), run in the order they were added, with ascending lines |
| `OnFrame(f func())` | a handler at line 251, once per frame |
| `Stop()` | remove all handlers, restore the interrupt as it was |
| `Count() byte` | number of handlers |

The dispatcher saves the runtime's registers `$02-$15` and the pointers
`$F9-$FE`, so handlers are ordinary Go functions. It programs the next
handler's line before calling the current one, so a slow handler delays
the next one but never skips it. A handler costs about 6 raster lines of
overhead. The CIA timer interrupt is off while handlers are installed.

After the last handler of the frame the dispatcher goes on to the
interrupt routine that was installed before it: normally the KERNAL's
keyboard scan and clock, and in a program with goroutines the task
switch first. So raster interrupts and goroutines work together; the
tasks are then switched once per frame.

One rule: frames are static, so a Go function must not be running in the
main program and in a handler at the same time (see
[Static frames](#static-frames)).

### c64/input — joystick and keyboard

```go
j := input.Joy(2)
if j&input.Left != 0 { x-- }
if j&input.Fire != 0 { shoot() }
k := input.WaitKey()
```

| Function | |
|---|---|
| `Joy(port byte) byte` | the pressed directions and fire button of port 1 or 2: bits `Up`, `Down`, `Left`, `Right`, `Fire` |
| `Key() byte` | the next key from the keyboard buffer, 0 if there is none |
| `WaitKey() byte` | wait for a key |
| `Pressed(row, col byte) bool` | whether the key at a keyboard matrix position is held (row = CIA1 port A bit, col = port B bit) |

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
| `Load(name, dev, addr) (end, err)` | load a file to `addr`; returns the address after its last byte |
| `LoadAbs(name, dev) (end, err)` | load a file to the address stored in its first two bytes |
| `Save(name, dev, start, end) err` | save `start..end-1` as a program file |
| `Command(dev, cmd) err` | send a DOS command (`"I0"`, `"V0"`, `"N0:NAME,ID"`, ...) |
| `CommandArg(dev, cmd, arg) err` | a command followed by an argument (`"S0:"` and a name); together up to 40 characters |
| `Scratch(dev, name) err`, `Rename(dev, from, to) err` | delete, rename a file |
| `Status(dev, buf) (n, code)` | the drive status text into `buf` (at most 255 bytes) and its two-digit error number (0 = ok, 62 = file not found, ...; 255 if the drive does not answer) |
| `Open(lfn, dev, sa, name) (File, err)` | open a file; `name` may carry type and mode (`"DATA,S,R"`, `"OUT,S,W"`) |
| `File.Get() (b, ok)` | one byte; `ok` is false at the end of the file or on an error |
| `File.Read(buf) uint16` | up to `len(buf)` bytes; returns how many |
| `File.Write(data []byte) err`, `File.WriteString(s) err` | |
| `File.EOF() bool`, `File.Close()` | |
| `OpenDir(lfn, dev) (*Dir, err)` | open the directory and read the header line; there is one directory at a time |
| `Dir.Next(e *DirEntry) bool` | the next entry; false after the last one, which sets `Free` |
| `Dir.Header`, `Dir.Free`, `Dir.Close()` | disk name and id; blocks free; close |
| `DirEntry` | `Blocks uint16`, `Name [16]byte`, `NameLen byte`, `Type [3]byte` (`"PRG"`, `"SEQ"`, ...), `NameString() string` |

Constants: `CommandChannel` (15); bits of `kernal.Readst`: `StatusEOF`,
`StatusTimeout`, `StatusMissing`.

Errors are KERNAL error codes (`kernal.Err...`, 0 = ok). Errors that the
drive reports, like "62, FILE NOT FOUND" while writing, are read with
`Status`. Names are PETSCII, as string literals are.

The work is assembly: a line of the directory is parsed with one change
of the channel, and a file is read and written without one per byte.
`DirEntry.NameString` returns the memory of the entry: the next entry
read into it changes the string.

### c64/mem — raw memory

```go
mem.Poke(0xd020, 0)
v := mem.Peek(0xdc00)
vec := mem.PeekWord(0x0314)         // little-endian 16-bit word
mem.PokeWord(0x0314, vec)
mem.Fill(0x0400, 1000, 32)          // clear the screen
mem.Copy(0xc000, 0x0400, 1000)      // save it
buf := mem.Bytes(0xc000, 256)       // a slice over memory
buf[0] = 1
```

| Function | |
|---|---|
| `Poke(addr uintptr, v byte)`, `Peek(addr uintptr) byte` | one byte |
| `PokeWord(addr uintptr, v uint16)`, `PeekWord(addr uintptr) uint16` | a 16-bit word, low byte first |
| `Copy(dst, src uintptr, n uint16)` | copy `n` bytes, front to back |
| `Fill(dst uintptr, n uint16, v byte)` | set `n` bytes to `v` |
| `Bytes(addr uintptr, n uint16) []byte` | the memory at `addr` as a slice |

The functions are calls. For a register at a fixed address, a variable
placed with `//c64:at` (as in `c64/hw`) is one `lda` or `sta`.

### c64/sys — program control

```go
state := sys.DisableInterrupts()
shared++                               // not interrupted
sys.RestoreInterrupts(state)

r := sys.Call(0xfff0, sys.Regs{P: 1})  // KERNAL PLOT with carry set
row, col := r.X, r.Y                   // the cursor
```

| Function | |
|---|---|
| `Exit()` | return to BASIC from anywhere, restoring what was saved at start |
| `Panic()` | stop the program like a failed check: red border, `PANIC:`, back to BASIC |
| `Sei()`, `Cli()` | disable, enable interrupts |
| `DisableInterrupts() (state byte)` | disable interrupts and return the state they were in |
| `RestoreInterrupts(state byte)` | enable interrupts again if they were enabled before |
| `Jsr(addr uint16, a byte)` | call machine code at `addr` with A = `a` |
| `Call(addr uint16, r Regs) Regs` | call machine code with A, X, Y and the carry flag from `r`; returns the registers and flags it ends with |
| `Regs` | `A, X, Y, P byte`; `Carry() bool` reports the carry flag after a call |

Use `Sei`/`Cli` where interrupts are known to be on, and the
`DisableInterrupts`/`RestoreInterrupts` pair in functions that may be
called with interrupts off already.

### c64/sd2iec — SD2IEC drives

The commands of the SD2IEC that a 1541 does not have: subdirectories,
disk images and the settings of the device, sent on the command channel
of the drive. Files are read and written with `c64/dos`, as on any drive.

```go
if sd2iec.Detect(8) {
	sd2iec.Cd(8, "GAMES")
	sd2iec.Mount(8, "DISK1.D64")          // the image is now the disk
	end, err := dos.Load("INTRO", 8, 0xc000)
	sd2iec.Unmount(8)
	sd2iec.CdRoot(8)
}
```

| Function | |
|---|---|
| `Detect(dev) bool` | whether device `dev` is an SD2IEC (it answers `UI` with its name) |
| `Cd(dev, path)` | change into a directory or a disk image; a path from the root starts with `/` |
| `CdParent(dev)`, `CdRoot(dev)` | to the parent directory (out of a disk image, too); to the root |
| `Mkdir(dev, name)`, `Rmdir(dev, name)` | create a directory; remove an empty one |
| `Mount(dev, image)`, `Unmount(dev)` | mount a disk image (D64, D71, D81, ...) of the current directory; leave it |
| `Status(dev, buf) (n, code)` | the status text of the last command, see `dos.Status` |
| `Check(dev) byte` | the error number of the last command: 0-19 are no errors |
| `Ok(dev) bool` | whether the last command worked (`Check` below 20) |
| `SetDevice(dev, number)` | another device number (4-30) until reset; store it with `SaveSettings` |
| `HideExtensions(dev, hide bool)` | show or hide the extensions (.PRG, .SEQ) of plain files |
| `ImagesAs(dev, mode)` | how disk images appear in directories: `ImagesAsFiles`, `ImagesAsDirs`, `ImagesAsBoth` |
| `SaveSettings(dev)` | store the settings in the EEPROM of the device |
| `Version(dev)` | ask for the firmware version; `Status` then reads it |
| `Command(dev, cmd)` | any other command |

A function returns 0 when the command was sent (else the KERNAL error).
What the device thought of it is in its status: `Status`, or `Check` for
the number. Error numbers: `ErrPathNotFound` (39), `ErrFileNotFound`
(62), `ErrFileExists` (63), `NoAnswer` (255).

In mimic: `mimic --machine c64 --option drive8=sd2iec --sd2iec-dir <folder>`.

### c64/uci — Ultimate command interface

The command interface of the 1541 Ultimate-II(+) and the Ultimate 64:
files on the storage of the Ultimate, TCP and UDP sockets, and control of
the machine, through four I/O registers at `$DF1C`.

The interface must be switched on in the menu of the Ultimate ("Command
Interface: Enabled"). Check with `Present` first: the other functions
wait for the answer of the Ultimate and never return without one.

```go
if uci.Present() {
	uci.Open("/Usb0/scores.txt", uci.ModeRead)
	n, err := uci.FileRead(buf[:])
	uci.Close()

	s, err := uci.TCPConnect("example.org", 80)
	uci.NetWrite(s, request[:])
	n, err = uci.NetRead(s, buf[:])
	uci.NetClose(s)
}
```

**Strings are converted to ASCII.** The Ultimate speaks ASCII. `string`
parameters (names, paths, hosts) are converted from PETSCII: unshifted
letters become small letters, shifted letters capitals. So with the
default `-charset upper` all letters are sent as small letters, with
`-charset mixed` as they are written in the source. Byte slices are sent
as they are, and what the Ultimate answers is not converted (use
`text.Petscii` to print it).

Files and directories (one file can be open at a time):

| Function | |
|---|---|
| `Present() bool` | whether the interface is there and switched on |
| `Identify(out) (n, err)` | name and version of the file interface |
| `Open(name, flags) err` | open a file: `ModeRead`, `ModeWrite`, `CreateNew` (fail if it exists), `CreateAlways` (replace it) |
| `Close() err` | close the open file |
| `FileRead(out) (n, err)` | up to `len(out)` bytes; fewer at the end of the file |
| `FileWrite(data []byte) err` | write bytes |
| `FileWriteString(s) err` | write text (up to 512 characters), as ASCII |
| `Seek(pos uint32) err` | move to a position in the open file |
| `FileInfo(out) (n, err)` | size (4 bytes), date and time (2 bytes each, FAT format), extension (3 bytes), attributes (1 byte), then the name |
| `FileSize() (size uint32, err)` | the size of the open file |
| `Delete(name) err`, `Mkdir(name) err` | |
| `Cd(path) err`, `Path(out) (n, err)` | change, read the current directory |
| `OpenDir() err`, `ReadDir() err` | read the current directory: after `ReadDir` each packet is one entry, an attribute byte (bit 4: directory) and the name; read it with `Read`, go on with `Accept` while that returns true |
| `Mount(drive, image) err`, `Unmount(drive) err` | a disk image on the drive of the Ultimate with IEC number `drive` (0: the drive used last) |
| `Time(out) (n, err)` | date and time of the clock: `"2026/11/11 12:34:56"` |

Network:

| Function | |
|---|---|
| `NetIdentify(out) (n, err)` | name and version of the network interface |
| `Interfaces() (count, err)` | number of network interfaces |
| `IPAddress(iface, out) (n, err)` | IP address, netmask and gateway of an interface, 4 bytes each |
| `TCPConnect(host, port) (socket, err)`, `UDPConnect(host, port) (socket, err)` | open a connection |
| `NetRead(socket, out) (n, err)` | what has arrived, up to `len(out)` and at most 510 bytes at a time; `ErrClosed`: the other side closed; `ErrNoData`: nothing has arrived yet |
| `NetWrite(socket, data) (sent, err)` | send bytes |
| `NetClose(socket) err` | |

The machine:

| Function | |
|---|---|
| `ControlIdentify(out) (n, err)` | name and version of the control interface |
| `Hardware(out) (n, err)` | the name of the hardware (`"ULTIMATE 64"`) |
| `Reboot() err` | restart the C64; does not return if it works |

Commands this package has no function for use the same steps the
functions use:

| Function | |
|---|---|
| `Request(target, command, params, out) (n, err)` | a whole command with one answer |
| `Begin(target, command)` | start a command for a target: `DOS1`, `DOS2`, `Network`, `Control` |
| `Put(b)`, `PutUint16(v)`, `PutBytes(data)`, `PutString(s)` | add parameters (a command can have 896 bytes; `PutString` converts to ASCII) |
| `Push() bool` | run the command and wait for the answer; false if the interface did not take it |
| `Read(buf) uint16` | the data of the current packet |
| `Status(buf) byte`, `Code() byte` | the status text (`"00,OK"`); the number at its start |
| `Accept() bool` | accept the current packet; true if another follows |
| `Finish(out) (n, err)` | collect the data of all packets after `Push` |

Errors are bytes: 0 = ok, else the number at the start of the status text
of the Ultimate: `ErrUnknownCommand` (21), `ErrFileNotFound` (82),
`ErrNoSuchDirectory` (83), `ErrNoFileToClose` (84), `ErrNoFileOpen` (85),
`ErrCannotReadDirectory` (86), `ErrNoInformation` (88), `ErrProhibited`
(98), `ErrNotImplemented` (99), or `ErrRejected` (255: the interface did
not take the command).

In mimic: `mimic --machine c64 --option uci=on --uci-dir <folder>`.

### c64/wic64 — WiFi module

The WiC64, a WiFi module for the user port: HTTP requests, a TCP
connection and information about the network.

```go
if wic64.Present() {
	n, err := wic64.HTTPGet("http://example.org/hello.txt", buf[:])
	...
}
```

**Strings are converted to ASCII**, as in `c64/uci`: `string` parameters
(URLs, hosts) go out as ASCII, with small letters for the default
`-charset upper`. Byte slices are sent as they are, and what comes back
is not converted.

| Function | |
|---|---|
| `Present() bool` | whether a WiC64 answers; waits about a second if there is none |
| `IsConnected() bool` | whether it is connected to a WiFi network |
| `Version(out)`, `IP(out)`, `MAC(out)`, `SSID(out)`, `RSSI(out)`, `LocalTime(out)` | information as text into `out`; each returns `(n, err)` |
| `StatusMessage(out) (n, err)` | the text of the last error (up to 40 bytes) |
| `HTTPGet(url, out) (n, err)` | fetch a URL (http://) and read the body into `out` |
| `HTTPPost(url, data, out) (n, err)` | post data and read the answer |
| `Server(out) (n, err)`, `SetServer(url) err` | the default server: a URL that starts with `!` is relative to it |
| `TCPOpen(hostAndPort) err` | open the TCP connection (one at a time): `"example.org:80"` |
| `TCPAvailable() (n, err)` | bytes that have arrived |
| `TCPRead(out) (n, err)` | read what has arrived; `ErrNetwork`: the connection is closed |
| `TCPWrite(data) err`, `TCPWriteString(s) err` | send bytes; text as ASCII (a `"\n"` in the source is sent as 13) |
| `TCPClose() err` | |
| `Echo(data, out) (n, err)` | send data and get it back: a test of the connection to the module |
| `SetWait(seconds)` | how long the package waits for a response (default about 10 seconds) |
| `SetRemoteTimeout(seconds) err` | how long the WiC64 waits for a server, for the next request (default 5 seconds) |

Every exchange is a request and a response. For commands without a
function, and for responses larger than your buffer:

| Function | |
|---|---|
| `Command(command, payload, out) (n, err)` | one exchange; what does not fit into `out` is dropped |
| `Request(command, payload) (n, err)` | send a request and receive the status; returns the length of the response data |
| `RequestString(command, s) (n, err)` | the same with text as the payload, sent as ASCII |
| `Read(buf) uint16` | the next bytes of the response |
| `Remaining() uint16` | bytes of the response that have not been read; the next request drops them |

```go
total, err := wic64.RequestString(wic64.CmdHTTPGet, "http://example.org/big.bin")
for err == 0 && wic64.Remaining() > 0 {
	n := wic64.Read(buf[:])
	// use buf[:n]
}
```

Command bytes: `CmdVersion`, `CmdHTTPGet`, `CmdIP`, `CmdSetServer`,
`CmdSSID`, `CmdRSSI`, `CmdServer`, `CmdMAC`, `CmdLocalTime`, `CmdTCPOpen`,
`CmdTCPRead`, `CmdTCPWrite`, `CmdVersionNumbers`, `CmdPostURL`,
`CmdStatusMessage`, `CmdPostData`, `CmdIsConnected`, `CmdTCPClose`,
`CmdTCPAvailable`, `CmdRemoteTimeout`, `CmdEcho`.

Errors are bytes: 0 = ok, `ErrInternal` (1), `ErrClient` (2: the request
was wrong), `ErrConnection` (3: no WiFi), `ErrNetwork` (4: no answer in
time), `ErrServer` (5: HTTP status outside 200-299), `ErrNoDevice` (255:
no WiC64 answered).

In mimic: `mimic --machine c64 --option userport=wic64` (with `--net off`
the module is there, but has no connection).

### c64/uaudio — Ultimate Audio sampler

The sampler of the 1541 Ultimate-II+ and the Ultimate 64. Seven voices
play 8- or 16-bit samples from the memory of the REU, each with its own
rate, volume and stereo position.

```go
if uaudio.Present() {
	// 8000 bytes of 8-bit sample data at the start of the REU
	v := uaudio.Voice(0)
	v.Sample(0, 8000)
	v.Rate(uaudio.Clock/11025 - 2)
	v.Volume(40)
	v.Pan(uaudio.Center)
	v.Play(0)
}
```

| Function | |
|---|---|
| `Present() bool` | whether the sampler is mapped |
| `Finished() byte` | the voices whose sample has ended (bit n: voice n), if they were started with the flag `IRQ` |
| `ClearFinished()`, `StopAll()` | clear the "finished" bits of all voices; stop all voices |
| `Rate(hz uint32) uint16` | the rate value for a sample rate in Hz (8-bit samples, Ultimate-II(+)); for a constant rate write `Clock/hz - 2` |
| `Voice(n)` | one of the voices 0-6 (`Voices` = 7) |
| `Voice.Sample(start, length uint32)` | the sample: its address in the REU and its length in bytes |
| `Voice.Rate(value uint16)` | playback speed: `Clock/hz - 2`, one less for 16-bit samples |
| `Voice.Volume(vol)`, `Voice.Pan(p)` | volume 0-63; stereo position `Left` (0) ... `Center` (8) ... `Right` (15) |
| `Voice.Repeat(start, end uint32)` | the loop for the flag `Repeat` (offsets from the start of the sample) |
| `Voice.Play(flags)` | start the sample from its beginning: `Repeat`, `IRQ`, `Bits16`, `Interleaved` or 0 |
| `Voice.Stop()`, `Voice.ClearFinished()` | |

Constants: `Clock` (6250000, 1541 Ultimate-II(+)), `ClockU64` (6666667,
Ultimate 64).

On the Ultimate, the REU must be enabled and "Map Ultimate Audio
$DF20-DFFF" switched on; the outputs of the sampler are routed in the
audio mixer. The sample data has to be in the REU. Samples are signed;
16-bit samples have the low byte first.

**Not tested on hardware.** The registers cannot be read back, and mimic
does not emulate the sampler: this package follows the FPGA source of the
Ultimate and has not run against hardware.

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
that. For bars with clean edges on every line the timing has to be exact
to the cycle, which takes assembly: see `examples/rasterbars`.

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

### Two tasks: a goroutine

A goroutine counts frames in the border colour while the main program
waits for a key. The two share nothing but the flag `stop`, a single
byte, so nothing needs protection. The goroutine calls only `hw.WaitFrame`,
an assembly function that `main` does not use.

```go
package main

import (
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/kernal"
)

var stop, stopped bool

func blink() {
	for !stop {
		for i := byte(0); i < 25; i++ {
			hw.WaitFrame()
		}
		hw.VIC.Border++
	}
	stopped = true
}

func main() {
	println("PRESS A KEY")
	go blink()
	for kernal.Getin() == 0 {
	}
	stop = true
	for !stopped { // let the goroutine finish its round
	}
	hw.VIC.Border = hw.LightBlue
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

### A turning cube

The cube is taken away with pen 0 from the view it was drawn with, then
projected with the new matrix and drawn again. `examples/cube3d` does the
same with double buffering, so that the picture never flickers;
`examples/perspective` adds a vanishing point.

```go
package main

import (
	"github.com/guidobonerz/c64_go/c64/g3d"
	"github.com/guidobonerz/c64_go/c64/gfx"
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/kernal"
)

// room for the corners and faces of the cube
var points [8]g3d.Point
var seen [6]byte
var view = g3d.View{Points: points[:], Seen: seen[:]}

func main() {
	gfx.Hires(hw.LightGreen, hw.Black)
	var m g3d.Matrix
	var ax, ay byte
	for !kernal.Stop() {
		m.SetRotation(ax, ay, 0)
		hw.WaitFrame()
		gfx.Pen = 0
		view.Draw(&g3d.Cube) // take the old picture away
		view.Project(&g3d.Cube, &m, 160, 100)
		gfx.Pen = 1
		view.Draw(&g3d.Cube)
		ax += 3
		ay += 5
	}
	gfx.Text()
}
```

### Boxes on the text screen

```go
package main

import (
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/input"
	"github.com/guidobonerz/c64_go/c64/text"
	"github.com/guidobonerz/c64_go/c64/ui"
)

func main() {
	text.Colors(hw.Black, hw.Black)
	text.Fill(0x20, hw.LightGrey)
	ui.TitledFrame(0, 0, 40, 25, ui.Square, hw.Blue, " MY PROGRAM ")
	ui.Frame(2, 2, 17, 7, ui.Round, hw.Yellow)
	text.PutString(4, 4, "ROUND", hw.LightGrey)
	// A panel clears what is under it.
	ui.TitledPanel(11, 9, 18, 6, ui.Round, hw.LightRed, " QUIT? ")
	text.PutString(14, 11, "YES     NO", hw.White)
	input.WaitKey()
	text.Clear()
}
```

### Formatting numbers

```go
package main

import (
	"github.com/guidobonerz/c64_go/c64/conv"
	"github.com/guidobonerz/c64_go/c64/hw"
	"github.com/guidobonerz/c64_go/c64/text"
)

func main() {
	var score uint32 = 4711
	var x int16 = -42

	// at the cursor
	println("ADDR $", conv.Hex16(0xd020), "SCORE", conv.DecPad(score, 6, '0'))
	conv.PrintBin8(0xa5)
	println()

	// anywhere on the screen
	text.PutString(30, 0, conv.DecPad(score, 8, ' '), hw.White)

	// several pieces in one text
	var b conv.Buf
	b.Str("X=")
	b.Int(int32(x))
	b.Str(" $")
	b.Hex8(byte(x))
	text.PutString(0, 24, b.String(), hw.Yellow)
}
```

`conv.Hex16` and `conv.DecPad` return views of the same buffer. In one
`print` that is fine, because `print` writes each argument before it
evaluates the next. Do not keep two such strings in variables.

### Playing notes

The frequencies are constants, so the program does without the note table
of `sound.NoteOn`.

```go
package main

import (
	"github.com/guidobonerz/c64_go/c64/kernal"
	"github.com/guidobonerz/c64_go/c64/sound"
)

var tune = [...]uint16{sound.FreqC4, sound.FreqE4, sound.FreqG4, sound.FreqC5}

func wait(j uint16) {
	start := kernal.Jiffies()
	for kernal.Jiffies()-start < j {
	}
}

func main() {
	sound.Reset()
	sound.Volume(15)
	sound.ADSR(0, 0, 8, 6, 4)
	for _, f := range tune {
		sound.Tone(0, f, sound.Sawtooth)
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
Many tunes load at `$1000`, which is inside all but the smallest c64_go
programs. Relocate those (for example with sidreloc) to `$8000` or
higher. Otherwise the assembler stops with:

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
	text.PrintBytes(buf[:n])
	text.Println("")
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
`text.CopyCharROM` switches the character ROM in and interrupts off while
it copies.

```go
package main

import (
	"github.com/guidobonerz/c64_go/c64/input"
	"github.com/guidobonerz/c64_go/c64/text"
)

const charset = 0x3000

var smiley = [8]byte{0x3c, 0x42, 0xa5, 0x81, 0xa5, 0x99, 0x42, 0x3c}

func main() {
	text.CopyCharROM(charset, false)
	text.DefineChar(charset, 1, &smiley) // screen code 1 = "A"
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
codegen.rs  opnd.rs: reachable functions only; 6510 code from the typed tree,
  │         one function at a time
  ▼
opt.rs      the optimizer, on the assembly of each function
  │
  ▼
codegen.rs  frames along the call graph, zero page, data, BSS; start and exit
  │         code; the sections of runtime.rat and of the packages' .rat files
  │         that the program refers to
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
main__add__f = $17
main__main__f = $16

main__main:
; main.go:8
        ldx #$03                  ; argument b
        lda #$02                  ; argument a
        jsr main__add
        sta hw__VIC+32            ; the result is in A: $d020
        rts

main__add:
        stx main__add__f+1        ; b into the frame
; main.go:5
        clc
        adc main__add__f+1        ; a is still in A
        rts
```

Points to notice:

* Arguments and results travel in A, X and Y. `a` is never stored: the
  optimizer saw that it is still in A when it is needed.
* The frames are in the zero page, and `add`'s frame starts where
  `main`'s ends.
* Constants stay immediates; addresses of globals and fields stay
  constant labels (`hw__VIC+32`), and accesses through them use absolute
  addressing.
* An expression is computed straight into its destination where that is
  safe: an assignment writes the variable, a `return` the result
  registers.
* Conditions (`&&`, `||`, `!`, comparisons) compile to branches, without a
  bool value in between.
* Indexing a small array uses `abs,y` addressing. Memory behind a pointer
  variable in the zero page is addressed as `(ptr),y`; other pointer
  accesses go through `zp_ptr0`.
* The source line of each Go statement is a comment, so the listing and
  VICE labels from rat map back to the Go code.

### The optimizer

The code generator works from memory to memory, one byte at a time.
`src/opt.rs` then works on the assembly of each function:

* **Branches and jumps.** Short branches in place of a branch over a
  jump, jump threading, removal of unreachable code and of labels nobody
  uses, tail calls (`jsr` + `rts` becomes `jmp`), and loop tests moved to
  the bottom of the loop.
* **A forward pass** follows the values in A, X and Y, in the function's
  own variables and in the runtime's registers. It removes reloads of
  values that are still in a register, replaces loads of known constants
  and copies, uses the `tax`/`stx` forms, addresses memory through a
  pointer variable in the zero page directly as `(ptr),y`, and merges
  `d % g` and `d / g` of the same operands into one division.
* **A backward pass** (liveness over the registers, the flags and the
  bytes of the frame) removes stores and computations whose result is
  never read.

What it may assume: the bytes of a function's frame whose address is
never taken are only read and written by the function itself, by name.
Frame bytes whose address is taken are left alone. The runtime's
registers do not survive a call. Everything else is memory that a call
or a store through a pointer can change, and hardware registers
(`//c64:at` variables) are never touched: every access to them stays, in
order.

### Calls and frames

After all functions are compiled, the frames are placed (see
[Static frames](#static-frames)): along the call graph, so that functions
that are never active together share memory, and in the zero page as far
as it has room. Functions that can interrupt anything (function values,
functions called from assembly, goroutines) get memory after everything
else. Zero page that is left over goes to the argument blocks of assembly
functions and to small package variables that start as zero, the most
used first.

### print and arithmetic

* **`print`/`println`**: constant text is stored in the code, right after
  a call of `rt_print_inline`, without setting up a pointer and a length.
  `println("a", x)` merges the separators and the final RETURN into the
  constant text. Numbers of up to 16 bits use a small 16-bit routine; the
  32-bit one is only in programs that print 32-bit values.
* **Multiply and divide**: byte routines (`rt_mul8`, `rt_divu8`) for
  8-bit operands; a 16 x 16 → 32 bit multiplication when both operands of
  a 32-bit product are converted 16-bit values (`int32(x) * int32(y)`);
  16- and 32-bit multiplications that stop when no bits are left; a
  32-bit division that skips leading zero bytes and uses a 16-bit
  remainder for small divisors.
* **Small steps**: `x += c` and `x -= c` with a small constant become
  `inc`/`dec`, or one addition with a branch for the carry.

### The runtime and the start code

`src/runtime.rat` is a list of sections separated by `;;;` lines, like
the `.rat` files of packages (see
[Sections](#sections-only-what-is-used)); a program gets the sections it
refers to. `rt_start` and `rt_exit` are not in that file: the compiler
writes them for each program from what the program touches (see
[Start and exit](#start-and-exit)).

### Source layout

| Path | |
|---|---|
| `src/main.rs` | the command line, the call to rat |
| `src/lexer.rs`, `src/parser.rs`, `src/ast.rs` | Go syntax |
| `src/loader.rs` | modules, packages, build tags, embedded library (`build.rs`) |
| `src/types.rs`, `src/check.rs` | types, sizes, constants, type checker |
| `src/codegen.rs`, `src/opnd.rs` | code generation, operands and addressing; frames, start and exit code |
| `src/opt.rs` | the optimizer over the assembly of each function |
| `src/runtime.rat` | the runtime, in sections |
| `src/petscii.rs`, `src/sid.rs` | string conversion, PSID files |
| `c64/...` | the library (Go and rat assembly) |
| `examples/` | example programs |
| `tests/e2e.rs`, `tests/programs` | end-to-end tests |
| `bench/` | size and speed against rust64 and oscar64 (`bench/run.ps1`) |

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

There is one test per program, and a test that fails when a directory
with a `main.go` under `tests/programs` has none.

| Test | Program | Covers |
|---|---|---|
| `core` | `core` | the language: 8/16/32-bit arithmetic, shifts, structs, methods, slices, strings, `range`, switch, generics, builtins, function values |
| `gor` | `gor` | goroutines: two counters and `main`, free tasks used again, a goroutine that never ends, goroutines together with a raster interrupt |
| `libs`, `libs2` | `libs`, `libs2` | the library: text, mem, sprites, sound, KERNAL, raster interrupts, conv, sys, ... |
| `dos` | `dos` | save, load, sequential files, directory, scratch on a D64 in drive 8 |
| `gfx`, `gfx_chars`, `gfx_unclipped` | `gfx`, `gfx/chars`, `gfx/unclipped` | drawing on the bitmaps, in the character sets, and without clipping |
| `g3d`, `g3d_fast`, `g3d_mc` | `g3d`, `g3d/fast`, `g3d/mc` | 3D bodies; with `fastlines`; in multicolour |
| `ui` | `ui` | boxes |
| `sd2iec`, `uci`, `wic64` | `sd2iec`, `uci`, `wic64` | the packages against mimic's emulated devices |
| `uaudio` | `uaudio` | the sampler package (mimic has no sampler: the registers are not emulated) |
| `examples` | | every program in `examples/` builds |
| `errors` | | programs that must be rejected, with their messages |

A test that needs an emulated device lists the options for mimic in a
file `mimic.args` next to its `main.go`, one argument per line; `{dir}`
stands for the directory of the test, and lines that start with `#` are
comments:

```
# an SD2IEC as drive 8, with the folder card as its SD card
--option
drive8=sd2iec
--sd2iec-dir
{dir}/card
```

The `errors` test compiles small programs and checks the message, for
example:

| Program | Message |
|---|---|
| `a = append(a, 1)` | `append needs a heap` |
| a function that calls itself | `recursion is not supported` |
| `var m map[int]int` | `maps are not supported` |
| `defer g()` | `defer is not supported` |
| `go println(1)` | `go needs a call of a function or method` |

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

### Size and speed

`bench/run.ps1` compares c64_go with rust64 (`../c64_rust`) and oscar64:
the size of every example that exists on all three sides, and the speed
of `pi`, `mandelbrot`, `julia` and `drawing`, measured with the timers of
CIA 2 in mimic's headless C64. The checksum must be the same in every row
of a program.

```
pwsh bench/run.ps1              everything
pwsh bench/run.ps1 -GoOnly      only the c64_go column
```

It uses the tools of the tests, and `RUST64_REPO` (default
`../c64_rust`), `OSCAR64` (default: on the `PATH`) and `node` for the
other columns. The results are in the README.

---

## 12. Troubleshooting

| Message or symptom | Cause and fix |
|---|---|
| `package "fmt" is not available` | only `unsafe` and `c64/...` can be imported; use `text`, `conv` or `println` |
| `append needs a heap` | use an array and a length counter, or a slice of an array |
| `interfaces and type assertions are not supported` | `panic("text")` and `println` work without interfaces |
| `recursion is not supported (static frames): a -> b -> a` | rewrite as a loop with an explicit stack array |
| `defer is not supported` | call the cleanup before each `return` |
| `channels are not supported` | goroutines share package variables; see [Goroutines](#goroutines) |
| `go needs a call of a function or method` | `go` with a builtin (`go println(1)`); wrap it in a function |
| `go needs a function written in Go` | `go` with an assembly function; call it from a small Go function |
| `go with a function value needs a func() without parameters and results` | only `func()` values can be started with `go` |
| `cannot use 70000 (untyped constant 70000) as int value (overflows)` | `int` is 16 bit; use `uint32` |
| `zero page is full: x does not fit` | too many `//c64:zp` variables; there are 122 bytes |
| `c64_go: program overlaps matrix at $4000` | the program is too large for `c64/gfx`; reduce it or move data above the bitmap |
| `c64_go: program and variables do not fit below $a000` | the program with its BSS is too large; shrink arrays |
| `cannot run rat` | put rat on the `PATH` or set `C64GO_RAT` |
| warning `... is used as a function value or goroutine and shares ...` | a handler or goroutine calls a function that `main` calls too; call it from one side only, or with interrupts off |
| text shows graphics characters | the string was written for the other character set: use `-charset mixed` with `text.Lowercase()`, or the default with upper case |
| text from a file or the network shows wrong letters | it is ASCII: convert each byte with `text.Petscii` |
| the Ultimate or the WiC64 does not find a file or host | `string` parameters are sent as small letters with the default character set; build with `-charset mixed` to send capitals |
| the program hangs after `irq.Add` | a handler calls a function the main program is also running; see the warning and keep handlers small |
| two goroutines started with the same function give wrong results | a function has one frame: write one function per goroutine |
| a counter shared by goroutines loses counts | put the update between `sys.Sei()` and `sys.Cli()` |
| the fourth `go` does not return | three goroutines are running, so it is a normal call |
| a goroutine crashes in deep calls | its stack has 64 bytes; keep its calls shallow |
| the screen stays in bitmap mode (or another register is not restored) after the program | the register was only changed through a computed pointer; see [Start and exit](#start-and-exit) |
| a `conv` text shows the wrong number | the functions share one buffer: use the text before the next call, or a `conv.Buf` |
| strange code after `c64_go asm . > out.rat` | the `.rat` file in the package directory is part of the package now; write it somewhere else |

---

## 13. Limitations and roadmap

The generated code works byte by byte on values in memory. The optimizer
removes much of the traffic, but tight compiled loops are still slower
than hand-written assembly; the library has its inner loops in assembly
for that reason.

Limits that follow from the design:

* No heap: no `append`, maps, string concatenation.
* Static frames: no recursion; a function runs in one task (main program,
  interrupt handler, goroutine) at a time.
* Goroutines: three besides `main`, 64 bytes of stack each, no channels.
* What the start code saves depends on the addresses the program names;
  registers changed only through computed pointers are not detected.
* `c64/uaudio` has not run against hardware.

Open, roughly in this order:

1. Narrow `int` arithmetic to 8 bits where the value range allows it.
2. Inline small functions.
3. Interfaces with static dispatch, closures without escaping variables,
   generic types, `append` with a bump allocator.
4. Channels for goroutines.
5. A sprite multiplexer.
6. C128 and VIC-20 targets (rat supports both platforms already).
