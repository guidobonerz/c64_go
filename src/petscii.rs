//! Conversion of Go string literals (UTF-8) to PETSCII.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Charset {
    /// Power-on set (upper case + graphics): 'a' and 'A' are both upper case.
    Upper,
    /// Lower/upper case set: 'a' lower case, 'A' upper case.
    Mixed,
}

fn special(c: char) -> Option<u8> {
    Some(match c {
        '\n' | '\r' => 0x0d,
        '£' => 0x5c,
        '↑' => 0x5e,
        '←' => 0x5f,
        'π' => 0xff,
        '_' => 0xa4,
        '|' => 0xdd,
        '~' => 0xa8,
        '`' => 0x27,
        '{' => 0x28,
        '}' => 0x29,
        _ => return None,
    })
}

/// Splits bytes into runes; bytes that are not valid UTF-8 stay single bytes.
fn runes(s: &[u8]) -> Vec<Result<char, u8>> {
    let mut out = vec![];
    let mut i = 0;
    while i < s.len() {
        let n = match s[i] {
            c if c < 0x80 => 1,
            c if c >= 0xf0 => 4,
            c if c >= 0xe0 => 3,
            c if c >= 0xc0 => 2,
            _ => 0,
        };
        if n > 0 && i + n <= s.len() {
            if let Ok(st) = std::str::from_utf8(&s[i..i + n]) {
                out.push(Ok(st.chars().next().unwrap()));
                i += n;
                continue;
            }
        }
        out.push(Err(s[i]));
        i += 1;
    }
    out
}

pub fn to_petscii(s: &[u8], cs: Charset) -> Vec<u8> {
    runes(s)
        .into_iter()
        .map(|r| match r {
            Err(b) => b,
            Ok(c) => {
                if let Some(b) = special(c) {
                    return b;
                }
                match c {
                    'a'..='z' => c as u8 - b'a' + 0x41,
                    'A'..='Z' if cs == Charset::Mixed => c as u8 - b'A' + 0xc1,
                    'A'..='Z' => c as u8 - b'A' + 0x41,
                    c if (c as u32) < 0x100 => c as u32 as u8,
                    _ => b'?',
                }
            }
        })
        .collect()
}

/// Length of a string after conversion (independent of the charset).
pub fn petscii_len(s: &[u8]) -> usize {
    runes(s).len()
}
