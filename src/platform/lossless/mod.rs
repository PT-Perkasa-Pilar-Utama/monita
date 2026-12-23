//! An uploaded picture made smaller without changing a pixel (decision Q66). A PNG is compressed
//! again; a JPEG or WebP keeps its picture data, which is already compressed. Every picture loses
//! its metadata, which can hold the place a photo was taken.
//!
//! The bytes come from strangers. Each format's reader walks the file with checked reads, so a
//! length that lies ends in `Broken`, never in a panic or a large allocation.

mod jpeg;
mod png;
mod webp;

/// The most pixels a picture may name. A small file can name far more, and the browser that opens
/// the ticket would unpack them all.
const MAX_PIXELS: u64 = 100_000_000;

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
    #[error("An image has more than 100 megapixels, so make it smaller.")]
    TooManyPixels,
}

/// What a format's reader found: the size and the rewritten file.
struct Clean {
    width: u32,
    height: u32,
    data: Vec<u8>,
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
    } = clean.ok_or(PictureError::Broken)?;
    if width == 0 || height == 0 {
        return Err(PictureError::Broken);
    }
    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err(PictureError::TooManyPixels);
    }
    let data = if ext == "png" {
        png::shrink(data)?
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
