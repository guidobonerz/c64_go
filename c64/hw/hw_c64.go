//go:build c64

package hw

// RasterLine returns the raster line of the beam (0-311 on PAL): $D012
// plus bit 7 of $D011.
func RasterLine() uint16

// WaitRaster busy-waits until the raster beam reaches line (0-255) in the
// next frame: it waits for the beam to be above the line, then for it to
// be at or below it, or for the next frame to start. (Comparing for
// equality would miss the line when one check takes longer than a raster
// line, and an interrupt handler may cover the whole rest of the frame.)
func WaitRaster(line byte)

// WaitFrame waits for the bottom of the visible screen (raster line 251),
// so that changes made afterwards do not tear.
func WaitFrame()
