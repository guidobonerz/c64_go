//! PSID/RSID files.

pub struct Sid {
    pub location: u16,
    pub init: u16,
    pub play: u16,
    pub songs: u16,
    pub start_song: u16,
    pub data: Vec<u8>,
}

pub fn parse(b: &[u8]) -> Result<Sid, String> {
    if b.len() < 0x76 || (&b[..4] != b"PSID" && &b[..4] != b"RSID") {
        return Err("not a PSID/RSID file".into());
    }
    let be = |o: usize| u16::from_be_bytes([b[o], b[o + 1]]);
    let off = be(6) as usize;
    if off > b.len() {
        return Err("data offset beyond the file".into());
    }
    let mut location = be(8);
    let mut data = &b[off..];
    if location == 0 {
        if data.len() < 2 {
            return Err("data too short".into());
        }
        location = u16::from_le_bytes([data[0], data[1]]);
        data = &data[2..];
    }
    let mut init = be(10);
    if init == 0 {
        init = location;
    }
    let play = be(12);
    if play == 0 {
        return Err("tune installs its own interrupt (play address 0); not supported".into());
    }
    Ok(Sid { location, init, play, songs: be(14), start_song: be(16), data: data.to_vec() })
}
