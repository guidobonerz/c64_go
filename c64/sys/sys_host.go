//go:build !c64

package sys

import "os"

func Exit()                   { os.Exit(0) }
func Sei()                    {}
func Cli()                    {}
func Jsr(addr uint16, a byte) {}
