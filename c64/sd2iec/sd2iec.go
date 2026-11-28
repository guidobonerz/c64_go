// Package sd2iec has the commands of the SD2IEC that a 1541 does not
// have: subdirectories, disk images, and the settings of the device, all
// sent on the command channel of the drive.
//
//	if sd2iec.Detect(8) {
//		sd2iec.Cd(8, "GAMES")
//		sd2iec.Mount(8, "DISK1.D64")          // the image is now the disk
//		end, err := dos.Load("INTRO", 8, 0xc000)
//		sd2iec.Unmount(8)
//		sd2iec.CdRoot(8)
//	}
//
// Files are read and written with c64/dos, as on any drive. A function
// returns 0 when the command was sent (else the KERNAL error); what the
// device thought of it is in its status (Status, or Check for the error
// number).
package sd2iec

import "github.com/guidobonerz/c64_go/c64/dos"

// How disk images appear in directories (ImagesAs).
const (
	ImagesAsFiles = 0 // the default
	ImagesAsDirs  = 1
	ImagesAsBoth  = 2
)

// Error numbers of Check. Numbers below 20 are no errors.
const (
	ErrPathNotFound = 39
	ErrFileNotFound = 62
	ErrFileExists   = 63
	NoAnswer        = 255 // the device does not answer
)

// The text the device answers "UI" with. (Small letters in the source
// are the unshifted PETSCII letters with every -charset, here and in the
// commands below.)
const id = "sd2iec"

// Detect reports whether device dev is an SD2IEC: it answers "UI" with
// its name.
func Detect(dev byte) bool {
	if dos.Command(dev, "ui") != 0 {
		return false
	}
	var s [40]byte
	n, _ := dos.Status(dev, s[:])
	m := byte(0)
	for i := byte(0); i < byte(n); i++ {
		c := s[i]
		if id[m] != c {
			m = 0
		}
		if id[m] == c {
			m++
			if m == 6 {
				return true
			}
		}
	}
	return false
}

// Status reads the status of the last command ("00, OK,00,00") into buf
// and returns its length and the error number; see dos.Status.
func Status(dev byte, buf []byte) (n uint16, code byte) { return dos.Status(dev, buf) }

// Check returns the error number of the last command: 0-19 are no
// errors; 39 = path not found, 62 = file not found, 63 = file exists, ...
// and 255 if the device does not answer.
func Check(dev byte) byte {
	var s [2]byte
	_, code := dos.Status(dev, s[:])
	return code
}

// Ok reports whether the last command worked (Check below 20).
func Ok(dev byte) bool { return Check(dev) < 20 }

// Cd changes into a directory (or a disk image) of the current
// directory. path can also be a path from the root: "/GAMES/ARCADE".
func Cd(dev byte, path string) byte {
	if len(path) > 0 && path[0] == '/' {
		return dos.CommandArg(dev, "cd/", path)
	}
	return dos.CommandArg(dev, "cd:", path)
}

// CdParent changes to the parent directory (out of a disk image, too).
func CdParent(dev byte) byte { return dos.Command(dev, "cd←") }

// CdRoot changes to the root directory of the card.
func CdRoot(dev byte) byte { return dos.Command(dev, "cd//") }

// Mkdir creates a directory.
func Mkdir(dev byte, name string) byte { return dos.CommandArg(dev, "md:", name) }

// Rmdir removes an empty directory.
func Rmdir(dev byte, name string) byte { return dos.CommandArg(dev, "rd:", name) }

// Mount mounts a disk image (D64, D71, D81, ...) of the current
// directory: from now on the device behaves like a drive with that disk.
func Mount(dev byte, image string) byte { return dos.CommandArg(dev, "cd:", image) }

// Unmount leaves the mounted disk image.
func Unmount(dev byte) byte { return CdParent(dev) }

// SetDevice gives the device another number (4-30) until it is reset;
// store it with SaveSettings.
func SetDevice(dev, number byte) byte {
	cmd := [4]byte{'U', '0', '>', number & 31}
	return dos.Command(dev, string(cmd[:]))
}

// HideExtensions shows or hides the file extensions (.PRG, .SEQ) of
// plain files.
func HideExtensions(dev byte, hide bool) byte {
	if hide {
		return dos.Command(dev, "xe+")
	}
	return dos.Command(dev, "xe-")
}

// ImagesAs sets how disk images appear in directories: ImagesAsFiles,
// ImagesAsDirs or ImagesAsBoth.
func ImagesAs(dev, mode byte) byte {
	cmd := [3]byte{'X', 'I', '0' + mode}
	return dos.Command(dev, string(cmd[:]))
}

// SaveSettings stores the settings in the EEPROM of the device.
func SaveSettings(dev byte) byte { return dos.Command(dev, "xw") }

// Version asks for the firmware version: afterwards Status reads it
// ("03,SD2IEC V1.0.0...").
func Version(dev byte) byte { return dos.Command(dev, "x?") }

// Command sends any other command ("XS:NAME", "CP2", ...).
func Command(dev byte, cmd string) byte { return dos.Command(dev, cmd) }
