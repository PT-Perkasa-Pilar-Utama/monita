//! Decodes a picture completely and throws the pixels away. A file made to break the program that
//! shows it is a file that does not decode, so it is refused here, in decoders that hold no
//! `unsafe` code, before a browser of the team opens it. Each decoder must also read the size that
//! was checked against the limit (`pixels`), before it makes room for the picture.

use std::io::Cursor;

use zune_jpeg::{
    JpegDecoder,
    zune_core::{colorspace::ColorSpace, options::DecoderOptions},
};

/// What a decoder may keep besides the pixels, such as a colour profile.
const SIDE_BYTES: usize = 4 * 1024 * 1024;
/// 16 megapixels of WebP, and what the decoder adds.
const WEBP_BYTES: usize = 160 * 1024 * 1024;

fn same(width: u32, height: u32, pixels: u64) -> Option<()> {
    (u64::from(width) * u64::from(height) == pixels).then_some(())
}

/// Row by row, so its memory does not follow the size. Checksums count.
pub fn png(data: &[u8], pixels: u64) -> bool {
    let limits = png::Limits { bytes: SIDE_BYTES };
    let read = || {
        let mut rows = png::Decoder::new_with_limits(Cursor::new(data), limits)
            .read_info()
            .ok()?;
        let (w, h) = rows.info().size();
        same(w, h, pixels)?;
        while rows.next_row().ok()?.is_some() {}
        rows.finish().ok()
    };
    read().is_some()
}

/// The headers and tables must be right. Damaged picture data passes, as it does in a browser:
/// the decoder's strict mode also refuses files that ffmpeg writes.
pub fn jpeg(data: &[u8], pixels: u64) -> bool {
    let read = || {
        let mut decoder =
            JpegDecoder::new_with_options(Cursor::new(data), DecoderOptions::new_safe());
        decoder.decode_headers().ok()?;
        let (w, h) = decoder.dimensions()?;
        same(w.try_into().ok()?, h.try_into().ok()?, pixels)?;
        // Brightness alone is a third of the memory. A picture for print has no such shortcut.
        let out = match decoder.input_colorspace()? {
            print @ (ColorSpace::CMYK | ColorSpace::YCCK) => print,
            _ => ColorSpace::Luma,
        };
        decoder.set_options(decoder.options().jpeg_set_out_colorspace(out));
        decoder.decode().ok()
    };
    read().is_some()
}

pub fn webp(data: &[u8], pixels: u64) -> bool {
    let read = || {
        let mut decoder = image_webp::WebPDecoder::new(Cursor::new(data)).ok()?;
        let (w, h) = decoder.dimensions();
        same(w, h, pixels)?;
        decoder.set_memory_limit(WEBP_BYTES);
        let mut pixels = vec![0; decoder.output_buffer_size().filter(|n| *n <= WEBP_BYTES)?];
        decoder.read_image(&mut pixels).ok()
    };
    read().is_some()
}
