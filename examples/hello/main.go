package main

import "github.com/guidobonerz/c64_go/c64/hw"

func fib(n byte) uint16 {
	a, b := uint16(0), uint16(1)
	for i := byte(0); i < n; i++ {
		a, b = b, a+b
	}
	return a
}

func main() {
	println("hello from c64_go")
	for i := byte(0); i < 10; i++ {
		print(fib(i), " ")
	}
	println()
	hw.VIC.Border = hw.Green
}
