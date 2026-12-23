//! JPEG: keeps the picture data byte for byte and drops the metadata segments. A phone stores a
//! photo sideways and names the rotation in the metadata, so that one value is written back.

use super::Clean;

const EXIF: &[u8] = b"Exif\0\0";
/// The Exif tag that says how to turn the picture, 1 to 8. From 5 on, width and height swap.
const ORIENTATION: u16 = 0x0112;

pub fn clean(data: &[u8]) -> Option<Clean> {
    let mut segments = Vec::with_capacity(data.len());
    let mut size = None;
    let mut turn = 1;
    let mut scanned = false;
    let mut at = 2;
    loop {
        // A file that stops after its picture data still opens in every browser.
        if scanned && at >= data.len() {
            break;
        }
        if *data.get(at)? != 0xFF {
            return None;
        }
        // Any number of 0xFF bytes may fill the space before a marker.
        while *data.get(at + 1)? == 0xFF {
            at += 1;
        }
        let marker = data[at + 1];
        // End of image. What follows it is not this picture: a phone hides a video there.
        if marker == 0xD9 {
            break;
        }
        let len = usize::from(u16::from_be_bytes(
            data.get(at + 2..at + 4)?.try_into().ok()?,
        ));
        let segment = data.get(at..at + 2 + len)?;
        let body = segment.get(4..)?;
        // A start-of-frame marker names the size; C4, C8 and CC are other segments.
        if matches!(marker, 0xC0..=0xCF) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
            let n = |i: usize| Some(u16::from_be_bytes(body.get(i..i + 2)?.try_into().ok()?));
            size = Some((u32::from(n(3)?), u32::from(n(1)?)));
        }
        if marker == 0xE1 && body.starts_with(EXIF) {
            turn = orientation(&body[EXIF.len()..]).unwrap_or(1);
        }
        if kept(marker, body) {
            segments.extend_from_slice(segment);
        }
        at += 2 + len;
        if marker == 0xDA {
            let end = scan_end(data, at);
            segments.extend_from_slice(&data[at..end]);
            at = end;
            scanned = true;
        }
    }
    let (mut width, mut height) = size.filter(|_| scanned)?;
    if turn >= 5 {
        (width, height) = (height, width);
    }
    let mut out = vec![0xFF, 0xD8];
    if turn > 1 {
        out.extend(turned(turn));
    }
    out.extend(segments);
    out.extend([0xFF, 0xD9]);
    Some(Clean {
        width,
        height,
        data: out,
    })
}

/// Everything but the application segments and comments, and of those the JFIF header, the
/// colour profile and Adobe's colour transform, which change how the picture looks.
fn kept(marker: u8, body: &[u8]) -> bool {
    match marker {
        0xE0 => body.starts_with(b"JFIF\0"),
        0xE2 => body.starts_with(b"ICC_PROFILE\0"),
        0xEE => body.starts_with(b"Adobe"),
        0xE1..=0xEF | 0xFE => false,
        _ => true,
    }
}

/// Where the picture data that starts at `from` stops: at the next marker. Inside the data 0xFF is
/// followed by 0x00 or by a restart marker, D0 to D7.
fn scan_end(data: &[u8], from: usize) -> usize {
    let mut at = from;
    while at + 1 < data.len() {
        if data[at] == 0xFF && !matches!(data[at + 1], 0x00 | 0xD0..=0xD7) {
            return at;
        }
        at += 1;
    }
    data.len()
}

/// The rotation in a TIFF block, whose first two bytes say its byte order.
fn orientation(tiff: &[u8]) -> Option<u8> {
    let little = tiff.starts_with(b"II");
    let u16_at = |i: usize| {
        let b: [u8; 2] = tiff.get(i..i.checked_add(2)?)?.try_into().ok()?;
        Some(if little {
            u16::from_le_bytes(b)
        } else {
            u16::from_be_bytes(b)
        })
    };
    let b: [u8; 4] = tiff.get(4..8)?.try_into().ok()?;
    let table = if little {
        u32::from_le_bytes(b)
    } else {
        u32::from_be_bytes(b)
    } as usize;
    for i in 0..usize::from(u16_at(table)?) {
        let entry = table.checked_add(2 + i * 12)?;
        if u16_at(entry)? == ORIENTATION {
            let turn = u8::try_from(u16_at(entry.checked_add(8)?)?).ok()?;
            return (1..=8).contains(&turn).then_some(turn);
        }
    }
    None
}

/// An Exif segment that holds the rotation and nothing else.
fn turned(turn: u8) -> Vec<u8> {
    let mut s = vec![0xFF, 0xE1, 0, 34];
    s.extend(EXIF);
    // Big-endian TIFF, its one table at byte 8, with one entry: the tag, a 16-bit number, one of
    // it, the value. Then no next table.
    s.extend(b"MM\0\x2A\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0");
    s.extend([turn, 0, 0, 0, 0, 0, 0]);
    s
}
