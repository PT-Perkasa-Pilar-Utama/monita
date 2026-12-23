//! An uploaded picture made smaller without changing a pixel (decision Q66). A PNG is compressed
//! again; a JPEG or WebP keeps its picture data, which is already compressed. Every picture loses
//! its metadata, which can hold the place a photo was taken, and must decode (`verify`).
//!
//! The bytes come from strangers. Each format's reader walks the file with checked reads, so a
//! length that lies ends in `Broken`, never in a panic or a large allocation.

mod jpeg;
mod png;
mod verify;
mod webp;

/// The most megapixels of a picture that decodes a part at a time; of one that is held whole, a
/// WebP or a progressive JPEG; and of an ordinary JPEG split into passes, which costs its decoder
/// about 25 bytes a pixel. Checking the heaviest file of each takes under 170 MB (Q67).
pub(crate) const MAX_MEGAPIXELS: u32 = 25;
pub(crate) const MAX_MEGAPIXELS_WHOLE: u32 = 13;
pub(crate) const MAX_MEGAPIXELS_SPLIT: u32 = 6;

#[derive(PartialEq, Eq)]
pub struct Picture {
    pub mime: &'static str,
    /// The file name's ending.
    pub ext: &'static str,
    /// The size it shows at, after a JPEG's rotation.
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

/// The size of the data in place of the data, so a picture never lands in a log.
impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self {
            mime,
            width,
            height,
            data,
            ..
        } = self;
        write!(f, "{mime} {width}x{height}, {} bytes", data.len())
    }
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum PictureError {
    #[error("Use PNG, JPEG or WebP images.")]
    Type,
    #[error("An image is damaged or did not arrive whole, so pick it again.")]
    Broken,
    #[error("Animated images are not taken, so send a still one.")]
    Animated,
    #[error("An image of this kind takes up to {0} megapixels, so make it smaller.")]
    TooManyPixels(u32),
}

/// What a format's reader found: the size and the rewritten file.
struct Clean {
    width: u32,
    height: u32,
    data: Vec<u8>,
    /// The limit for a picture of this kind.
    megapixels: u32,
    animated: bool,
}

/// Blocks for up to a few seconds on a large PNG, and unpacks it in memory: call it on a blocking
/// thread, one at a time.
pub fn compress(data: &[u8]) -> Result<Picture, PictureError> {
    let (mime, ext, clean) = if data.starts_with(png::SIGNATURE) {
        ("image/png", "png", png::clean(data))
    } else if data.starts_with(&[0xFF, 0xD8, 0xFF]) {
        ("image/jpeg", "jpg", jpeg::clean(data))
    } else if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP") {
        ("image/webp", "webp", webp::clean(data))
    } else {
        return Err(PictureError::Type);
    };
    let Clean {
        width,
        height,
        data,
        megapixels,
        animated,
    } = clean.ok_or(PictureError::Broken)?;
    if width == 0 || height == 0 {
        return Err(PictureError::Broken);
    }
    if animated {
        return Err(PictureError::Animated);
    }
    let pixels = u64::from(width) * u64::from(height);
    if pixels > u64::from(megapixels) * 1_000_000 {
        return Err(PictureError::TooManyPixels(megapixels));
    }
    let decodes = match ext {
        "png" => verify::png(&data, pixels),
        "jpg" => verify::jpeg(&data, pixels),
        _ => verify::webp(&data, pixels),
    };
    if !decodes {
        return Err(PictureError::Broken);
    }
    let data = if ext == "png" {
        png::shrink(data, png::MAX_RAW)?
    } else {
        data
    };
    Ok(Picture {
        mime,
        ext,
        width,
        height,
        data,
    })
}

#[cfg(test)]
mod tests;
