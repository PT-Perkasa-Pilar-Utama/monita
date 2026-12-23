//! PNG: drops the metadata chunks, then compresses the pixels again with OxiPNG.

use std::time::Duration;

use super::{Clean, PictureError};

pub const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// The chunks that are the picture, and those that change how it looks.
const KEPT: [&[u8; 4]; 13] = [
    b"PLTE", b"IDAT", b"IEND", b"tRNS", b"gAMA", b"cHRM", b"sBIT", b"sRGB", b"iCCP", b"cICP",
    b"mDCV", b"cLLI", b"pHYs",
];
/// The frames of an animated picture. They stay only when `acTL` says so before the first pixel,
/// as a browser reads them. The encoder takes any frame at its word and makes room for its size.
const FRAMES: [&[u8; 4]; 2] = [b"fcTL", b"fdAT"];

/// The most bytes the pixels may unpack to for `shrink`: 3840 x 2160 with transparency. Memory
/// follows this number, about 3 times it (decision Q67).
const MAX_RAW: usize = 32 * 1024 * 1024;
const LEVEL: u8 = 2;
const TIME: Duration = Duration::from_secs(5);

pub fn clean(data: &[u8]) -> Option<Clean> {
    let mut out = SIGNATURE.to_vec();
    let mut size = None;
    let mut pixels = false;
    let mut animated = false;
    let mut rest = data.get(SIGNATURE.len()..)?;
    loop {
        // Length, name, body, checksum.
        let len = u32::from_be_bytes(rest.get(..4)?.try_into().ok()?) as usize;
        let name: &[u8; 4] = rest.get(4..8)?.try_into().ok()?;
        let end = len.checked_add(12)?;
        let chunk = rest.get(..end)?;
        if size.is_none() {
            // The header comes first and is 13 bytes.
            if name != b"IHDR" || len != 13 {
                return None;
            }
            let at = |i: usize| Some(u32::from_be_bytes(chunk.get(i..i + 4)?.try_into().ok()?));
            size = Some((at(8)?, at(12)?));
            out.extend_from_slice(chunk);
        } else if name == b"acTL" && !pixels {
            animated = true;
            out.extend_from_slice(chunk);
        } else if KEPT.contains(&name) || (animated && FRAMES.contains(&name)) {
            pixels |= name == b"IDAT";
            out.extend_from_slice(chunk);
        } else if name[0].is_ascii_uppercase() {
            // A second header, or a part of the picture that no browser knows.
            return None;
        }
        if name == b"IEND" {
            break;
        }
        rest = &rest[end..];
    }
    let (width, height) = size?;
    Some(Clean {
        width,
        height,
        data: out,
    })
}

/// The same pixels in fewer bytes. A picture that unpacks past `MAX_RAW`, or is animated, stays as
/// it is.
pub fn shrink(data: Vec<u8>) -> Result<Vec<u8>, PictureError> {
    if animated(&data) {
        return Ok(data);
    }
    let mut options = oxipng::Options::from_preset(LEVEL);
    options.timeout = Some(TIME);
    options.max_decompressed_size = Some(MAX_RAW);
    match oxipng::optimize_from_memory(&data, &options) {
        Ok(smaller) => Ok(smaller),
        // With any other number, the pixels unpack past the size the header names.
        Err(oxipng::PngError::InflatedDataTooLong(MAX_RAW)) => Ok(data),
        Err(_) => Err(PictureError::Broken),
    }
}

/// `clean` leaves `acTL` only in an animated PNG, and before the pixels.
fn animated(data: &[u8]) -> bool {
    let head = data
        .windows(4)
        .position(|w| w == b"IDAT")
        .map_or(data, |i| &data[..i]);
    head.windows(4).any(|w| w == b"acTL")
}
