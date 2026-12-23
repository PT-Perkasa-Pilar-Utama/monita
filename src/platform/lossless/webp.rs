//! WebP: keeps the picture chunks byte for byte and drops the Exif and XMP chunks.

use super::{Clean, MAX_MEGAPIXELS_WHOLE};

const KEPT: [&[u8; 4]; 5] = [b"VP8X", b"ICCP", b"ALPH", b"VP8 ", b"VP8L"];
/// The bits of the VP8X header that say an Exif or XMP chunk follows.
const METADATA: u8 = 0b0000_1100;

pub fn clean(data: &[u8]) -> Option<Clean> {
    let mut out = b"RIFF\0\0\0\0WEBP".to_vec();
    let mut size = None;
    let mut picture = false;
    let mut animated = false;
    let mut rest = data.get(12..)?;
    while !rest.is_empty() {
        // Name, length, body, and a byte that pads an odd length.
        let name: &[u8; 4] = rest.get(..4)?.try_into().ok()?;
        let len = u32::from_le_bytes(rest.get(4..8)?.try_into().ok()?) as usize;
        let body = rest.get(8..len.checked_add(8)?)?;
        if KEPT.contains(&name) {
            if matches!(name, b"VP8X" | b"VP8 " | b"VP8L") {
                // VP8X comes first or not at all. The picture after it names its size again, and
                // the decoder unpacks that one, so the two must be the same.
                let named = size_of(name, body)?;
                if size.is_some_and(|s| s != named || name == b"VP8X") {
                    return None;
                }
                size = Some(named);
                picture |= name != b"VP8X";
            } else if size.is_none() {
                return None;
            }
            let at = out.len();
            out.extend_from_slice(&rest[..8]);
            out.extend_from_slice(body);
            if len % 2 == 1 {
                out.push(0);
            }
            if name == b"VP8X" {
                out[at + 8] &= !METADATA;
            }
        }
        animated |= matches!(name, b"ANIM" | b"ANMF");
        // A last chunk of odd length may lack its padding.
        rest = rest.get(8 + len + len % 2..).unwrap_or_default();
    }
    let (width, height) = size.filter(|_| picture || animated)?;
    let riff = u32::try_from(out.len() - 8).ok()?;
    out[4..8].copy_from_slice(&riff.to_le_bytes());
    Some(Clean {
        width,
        height,
        data: out,
        megapixels: MAX_MEGAPIXELS_WHOLE,
        animated,
    })
}

fn size_of(name: &[u8; 4], b: &[u8]) -> Option<(u32, u32)> {
    match name {
        b"VP8X" => {
            let n = |i: usize| {
                let b = b.get(i..i + 3)?;
                Some(u32::from_le_bytes([b[0], b[1], b[2], 0]) + 1)
            };
            Some((n(4)?, n(7)?))
        }
        b"VP8 " if b.get(3..6)? == [0x9D, 0x01, 0x2A] => {
            let n = |i: usize| {
                let b: [u8; 2] = b.get(i..i + 2)?.try_into().ok()?;
                Some(u32::from(u16::from_le_bytes(b) & 0x3FFF))
            };
            Some((n(6)?, n(8)?))
        }
        b"VP8L" if *b.first()? == 0x2F => {
            let bits = u32::from_le_bytes(b.get(1..5)?.try_into().ok()?);
            Some(((bits & 0x3FFF) + 1, ((bits >> 14) & 0x3FFF) + 1))
        }
        _ => None,
    }
}
