//go:build !c64

package sys

import "os"

func Exit()                         { os.Exit(0) }
func Panic()                        { panic("sys.Panic") }
func Sei()                          {}
func Cli()                          {}
func DisableInterrupts() byte       { return 0 }
func RestoreInterrupts(state byte)  {}
func Jsr(addr uint16, a byte)       {}
func Call(addr uint16, r Regs) Regs { return r }
