//go:build c64

package main

// The stable raster interrupt in raster.rat.

// rasterStart installs the raster interrupt.
func rasterStart()

// rasterStop removes it and restores the KERNAL interrupt.
func rasterStop()

// rasterColors returns the address of the colour table: one byte per
// raster line, 96 bytes.
func rasterColors() uintptr

// rasterWait waits until the bars of this frame have been drawn.
func rasterWait()
