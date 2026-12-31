//! Makes a text smaller for the storage of the browser, that counts letters and not bytes.

use miniz_oxide::{deflate, inflate};

/// Before a packed text. A text from before 0.18.0 is as the game gave it, and does not begin like this.
const MARK: &str = "\u{1}packed:";
/// Each letter carries 15 bits. From this one on there are enough of them, and none is half of
/// another one.
const FIRST: u32 = 0x100;
const BITS: u32 = 15;
/// The fastest one. The best one takes twice as long, and leaves a fourth less.
const LEVEL: u8 = 1;

pub(crate) fn pack(text: &str) -> String {
    let bytes = deflate::compress_to_vec(text.as_bytes(), LEVEL);
    let mut packed = String::with_capacity(MARK.len() + bytes.len() * 8 / BITS as usize * 3 + 3);
    packed.push_str(MARK);
    let (mut held, mut count) = (0_u32, 0);
    let mut push = |bits: u32| packed.extend(char::from_u32(FIRST + bits));
    for byte in bytes {
        held = held << 8 | u32::from(byte);
        count += 8;
        if count >= BITS {
            count -= BITS;
            push(held >> count);
            held &= (1 << count) - 1;
        }
    }
    if count > 0 {
        push(held << (BITS - count));
    }
    packed
}

/// `None` if it is damaged.
pub(crate) fn unpack(text: String) -> Option<String> {
    let Some(packed) = text.strip_prefix(MARK) else { return Some(text) };
    let mut bytes = Vec::with_capacity(packed.len());
    let (mut held, mut count) = (0_u32, 0);
    for letter in packed.chars() {
        let bits = u32::from(letter).checked_sub(FIRST).filter(|bits| bits >> BITS == 0)?;
        held = held << BITS | bits;
        count += BITS;
        while count >= 8 {
            count -= 8;
            bytes.push((held >> count) as u8);
            held &= (1 << count) - 1;
        }
    }
    String::from_utf8(inflate::decompress_to_vec(&bytes).ok()?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_comes_back_as_it_was() {
        let long: String = (0..5000_u32)
            .map(|index| format!("{{\"name\":\"Ñandú {}\"}}", index.wrapping_mul(2_654_435_761)))
            .collect();
        // With every length, the last letter carries a different number of bits.
        for end in (0..40).chain([long.len()]) {
            let text: String = long.chars().take(end).collect();
            let packed = pack(&text);
            assert_eq!(unpack(packed).as_deref(), Some(text.as_str()), "{end}");
        }
        let letters = pack(&long).encode_utf16().count();
        assert!(letters * 4 < long.len(), "{letters} of {}", long.len());
    }

    #[test]
    fn a_text_from_before_is_still_read() {
        for text in ["", "{\"version\":2}"] {
            assert_eq!(unpack(text.to_owned()).as_deref(), Some(text));
        }
    }

    #[test]
    fn a_damaged_text_is_not_read() {
        let packed = pack("the town of somebody, that was there for many years");
        let letters: Vec<char> = packed.chars().collect();
        let half: String = letters[..letters.len() / 2].iter().collect();
        assert_eq!(unpack(half), None);
        assert_eq!(unpack(format!("{MARK}plain")), None);
    }
}
