//go:build !c64

package hw

// On the host there is no beam: the waits return at once.

func RasterLine() uint16 {
	return uint16(VIC.Raster) | uint16(VIC.Control1&0x80)<<1
}

func WaitRaster(line byte) {}

func WaitFrame() {}
