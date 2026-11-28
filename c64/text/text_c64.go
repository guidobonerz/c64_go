//go:build c64

package text

// ScreenCode converts a PETSCII character to a screen code.
func ScreenCode(c byte) byte

// PutChar writes a screen code and its colour.
func PutChar(col, row, code, color byte)

// PutString writes s (PETSCII) at a position with a colour, without
// moving the cursor.
func PutString(col, row byte, s string, color byte)

// PutCodes writes screen codes at a position with a colour, without
// moving the cursor: PutString without the conversion.
func PutCodes(col, row byte, codes []byte, color byte)

// Fill fills the whole screen with a screen code and colour.
func Fill(code, color byte)

// FillRect fills a rectangle (w up to 40 columns, h rows) with a screen
// code and colour.
func FillRect(col, row, w, h, code, color byte)
