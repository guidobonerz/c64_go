//go:build !c64

package dos

import "github.com/guidobonerz/c64_go/c64/kernal"

// The host versions of what dos.rat does on the C64.

func push(s string) {
	for i := 0; i < len(s) && nameLen < 40; i++ {
		name[nameLen] = s[i]
		nameLen++
	}
}

func send(dev byte) (err byte) {
	err = Command(dev, string(name[:nameLen]))
	nameLen = 0
	return err
}

func Command(dev byte, cmd string) (err byte) {
	kernal.Setnam(cmd)
	kernal.Setlfs(CommandChannel, dev, CommandChannel)
	err = kernal.Open()
	kernal.Close(CommandChannel)
	return err
}

func Status(dev byte, buf []byte) (n uint16, code byte) {
	kernal.Setnam("")
	kernal.Setlfs(CommandChannel, dev, CommandChannel)
	if kernal.Open() != 0 || kernal.Chkin(CommandChannel) != 0 {
		kernal.Close(CommandChannel)
		return 0, 255
	}
	max := uint16(len(buf))
	if max > 255 {
		max = 255
	}
	for {
		c := kernal.Chrin()
		st := kernal.Readst()
		if c == kernal.Return || st&StatusMissing != 0 {
			break
		}
		if n < max {
			buf[n] = c
			n++
		}
		if st != 0 {
			break
		}
	}
	kernal.Clrchn()
	kernal.Close(CommandChannel)
	if n >= 2 {
		code = (buf[0]&15)*10 + buf[1]&15
	}
	return n, code
}

func Open(lfn, dev, sa byte, name string) (f File, err byte) {
	kernal.Setnam(name)
	kernal.Setlfs(lfn, dev, sa)
	err = kernal.Open()
	if err != 0 {
		kernal.Close(lfn)
	}
	return File{lfn: lfn}, err
}

func (f *File) Get() (b byte, ok bool) {
	if f.eof || kernal.Chkin(f.lfn) != 0 {
		return 0, false
	}
	b = kernal.Chrin()
	st := kernal.Readst()
	kernal.Clrchn()
	if st != 0 {
		f.eof = true
	}
	if st&^StatusEOF != 0 {
		return 0, false
	}
	return b, true
}

func (f *File) Read(buf []byte) uint16 {
	if f.eof || kernal.Chkin(f.lfn) != 0 {
		return 0
	}
	n := uint16(0)
	for n < uint16(len(buf)) {
		c := kernal.Chrin()
		st := kernal.Readst()
		if st != 0 {
			f.eof = true
		}
		if st&^StatusEOF != 0 {
			break
		}
		buf[n] = c
		n++
		if st != 0 {
			break
		}
	}
	kernal.Clrchn()
	return n
}

func (f *File) Write(data []byte) (err byte) {
	if err = kernal.Chkout(f.lfn); err != 0 {
		return err
	}
	for _, b := range data {
		kernal.Chrout(b)
	}
	kernal.Clrchn()
	return 0
}

func (f *File) WriteString(s string) (err byte) { return f.Write([]byte(s)) }

func OpenDir(lfn, dev byte) (*Dir, byte) {
	d := &dirState
	*d = Dir{}
	f, err := Open(lfn, dev, 0, "$")
	d.f = f
	if err != 0 {
		d.done = true
		return d, err
	}
	d.f.Get() // load address
	d.f.Get()
	d.Next(&d.Header)
	return d, 0
}

func (d *Dir) Next(e *DirEntry) bool {
	if d.done {
		return false
	}
	if !d.line(e) || e.NameLen == 0 {
		d.Free = e.Blocks
		d.done = true
		return false
	}
	return true
}

// line parses one BASIC line of the directory listing.
func (d *Dir) line(e *DirEntry) bool {
	*e = DirEntry{Type: [3]byte{' ', ' ', ' '}}
	lo, ok1 := d.f.Get()
	hi, ok2 := d.f.Get()
	if !ok1 || !ok2 || lo == 0 && hi == 0 {
		return false
	}
	blo, _ := d.f.Get()
	bhi, _ := d.f.Get()
	e.Blocks = uint16(bhi)<<8 | uint16(blo)
	state := 0 // 0 before the name, 1 in the name, 2 after it
	t := byte(0)
	for {
		c, ok := d.f.Get()
		if !ok || c == 0 {
			break
		}
		switch {
		case c == '"':
			state++
		case state == 1:
			if e.NameLen < 16 {
				e.Name[e.NameLen] = c
				e.NameLen++
			}
		case state == 2 && c != ' ' && t < 3:
			e.Type[t] = c
			t++
		}
	}
	return true
}
