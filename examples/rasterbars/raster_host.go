//go:build !c64

package main

// Stand-ins for the host: the program only builds there.

func rasterStart()          {}
func rasterStop()           {}
func rasterColors() uintptr { return 0xc000 }
func rasterWait()           {}
