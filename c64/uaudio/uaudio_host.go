//go:build !c64

package uaudio

// The host has no sampler.

func Present() bool                                 { return false }
func Finished() byte                                { return 0 }
func set1(voice, reg, value byte)                   {}
func set(voice, reg byte, value uint32, bytes byte) {}
