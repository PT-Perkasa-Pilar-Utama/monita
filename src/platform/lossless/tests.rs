use super::*;

const SHOT: &[u8] = include_bytes!("../../../tests/fixtures/shot.png");
const PHOTO: &[u8] = include_bytes!("../../../tests/fixtures/photo.jpg");
const PROGRESSIVE: &[u8] = include_bytes!("../../../tests/fixtures/progressive.jpg");
const LOSSY: &[u8] = include_bytes!("../../../tests/fixtures/lossy.webp");
const LOSSLESS: &[u8] = include_bytes!("../../../tests/fixtures/lossless.webp");
const ALPHA: &[u8] = include_bytes!("../../../tests/fixtures/alpha.webp");
const ANIMATED: &[u8] = include_bytes!("../../../tests/fixtures/animated.webp");
const FFMPEG: &[u8] = include_bytes!("../../../tests/fixtures/ffmpeg.jpg");
const CMYK: &[u8] = include_bytes!("../../../tests/fixtures/cmyk.jpg");

fn has(data: &[u8], needle: &[u8]) -> bool {
    data.windows(needle.len()).any(|w| w == needle)
}

/// `photo.jpg` with a segment put right after its first two bytes.
fn photo_with(marker: u8, body: &[u8]) -> Vec<u8> {
    let mut v = vec![0xFF, 0xD8, 0xFF, marker];
    v.extend(u16::try_from(body.len() + 2).unwrap().to_be_bytes());
    v.extend(body);
    v.extend(&PHOTO[2..]);
    v
}

/// An Exif block with the rotation and a place, in either byte order.
fn exif(turn: u8, little: bool) -> Vec<u8> {
    let mut v = b"Exif\0\0".to_vec();
    if little {
        v.extend(b"II\x2A\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0");
        v.extend([turn, 0, 0, 0]);
    } else {
        v.extend(b"MM\0\x2A\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01");
        v.extend([0, turn, 0, 0]);
    }
    v.extend(b"\0\0\0\0GPS 6.2S 106.8E");
    v
}

/// A grey PNG that names a size and carries `raw` as its pixels.
fn png_of(width: u32, height: u32, raw: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let chunk = |name: &[u8; 4], body: &[u8]| {
        let mut crc = flate2::Crc::new();
        crc.update(name);
        crc.update(body);
        let mut v = u32::try_from(body.len()).unwrap().to_be_bytes().to_vec();
        v.extend(name);
        v.extend(body);
        v.extend(crc.sum().to_be_bytes());
        v
    };
    let mut head = [width.to_be_bytes(), height.to_be_bytes()].concat();
    head.extend([8, 0, 0, 0, 0]);
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    z.write_all(raw).unwrap();
    let mut v = png::SIGNATURE.to_vec();
    v.extend(chunk(b"IHDR", &head));
    v.extend(chunk(b"IDAT", &z.finish().unwrap()));
    v.extend(chunk(b"IEND", b""));
    v
}

#[test]
fn a_png_gets_smaller_and_loses_its_comment() {
    assert!(has(SHOT, b"GPS"), "the fixture carries a comment");
    let p = compress(SHOT).unwrap();
    assert_eq!((p.mime, p.width, p.height), ("image/png", 120, 80));
    assert!(p.data.len() < SHOT.len(), "{} bytes", p.data.len());
    assert!(!has(&p.data, b"GPS"));
}

#[test]
fn a_png_too_large_to_unpack_keeps_its_pixels_as_sent() {
    // 120 x 80 with transparency unpacks to 80 rows of 481 bytes.
    let kept = png::shrink(SHOT.to_vec(), 38_479).unwrap();
    assert_eq!(kept, SHOT);
    assert!(png::shrink(SHOT.to_vec(), 38_480).unwrap().len() < SHOT.len());
}

#[test]
fn a_png_that_lies_about_its_size_is_refused() {
    let bomb = png_of(10, 10, &vec![0; 1_000_000]);
    assert_eq!(compress(&bomb), Err(PictureError::Broken));
    assert_eq!(
        compress(&png_of(100_000, 100_000, &[0; 10])),
        Err(PictureError::TooManyPixels(25))
    );
    assert_eq!(
        compress(&png_of(0, 10, &[0; 10])),
        Err(PictureError::Broken)
    );
}

#[test]
fn a_jpeg_keeps_its_picture_data_and_loses_the_place_it_was_taken() {
    let plain = compress(PHOTO).unwrap();
    assert_eq!(
        (plain.mime, plain.width, plain.height),
        ("image/jpeg", 40, 20)
    );
    for (marker, body) in [
        (0xE1, exif(1, true)),
        (0xFE, b"GPS 6.2S".to_vec()),
        (0xE2, b"MPF\0GPS".to_vec()),
    ] {
        assert_eq!(
            compress(&photo_with(marker, &body)).unwrap(),
            plain,
            "{marker:x}"
        );
    }
    let profile = photo_with(0xE2, b"ICC_PROFILE\0\x01\x01colours");
    assert!(has(&compress(&profile).unwrap().data, b"ICC_PROFILE\0"));
}

#[test]
fn a_sideways_photo_stays_upright_and_shows_at_its_turned_size() {
    for little in [true, false] {
        let p = compress(&photo_with(0xE1, &exif(6, little))).unwrap();
        assert_eq!((p.width, p.height), (20, 40));
        assert!(!has(&p.data, b"GPS"));
        assert_eq!(
            compress(&p.data).unwrap(),
            p,
            "the rotation is still readable"
        );
    }
    let upside_down = compress(&photo_with(0xE1, &exif(3, true))).unwrap();
    assert_eq!((upside_down.width, upside_down.height), (40, 20));
    let nonsense = compress(&photo_with(0xE1, &exif(9, true))).unwrap();
    assert_eq!(nonsense, compress(PHOTO).unwrap());
}

#[test]
fn a_progressive_jpeg_keeps_every_scan_and_what_follows_the_picture_is_cut() {
    let p = compress(PROGRESSIVE).unwrap();
    assert_eq!((p.width, p.height), (40, 20));
    let scans = |d: &[u8]| d.windows(2).filter(|w| *w == [0xFF, 0xDA]).count();
    assert!(scans(PROGRESSIVE) > 1);
    assert_eq!(scans(&p.data), scans(PROGRESSIVE));
    let video = [PROGRESSIVE, b"ftypmp42 a video"].concat();
    assert_eq!(compress(&video).unwrap(), p);
    let no_end = &PROGRESSIVE[..PROGRESSIVE.len() - 2];
    assert_eq!(
        compress(no_end).unwrap(),
        p,
        "a missing end marker is put back"
    );
}

#[test]
fn a_webp_keeps_its_picture_and_loses_exif_and_xmp() {
    for (file, name) in [(LOSSY, "lossy"), (LOSSLESS, "lossless"), (ALPHA, "alpha")] {
        let p = compress(file).unwrap();
        assert_eq!(
            (p.mime, p.width, p.height),
            ("image/webp", 40, 20),
            "{name}"
        );
        assert_eq!(p.data, file, "{name} has nothing to drop");
    }
    let mut tagged = ALPHA.to_vec();
    assert_eq!(&tagged[12..16], b"VP8X");
    tagged[20] |= 0b0000_1100;
    for name in [b"EXIF", b"XMP "] {
        tagged.extend(name);
        tagged.extend(3u32.to_le_bytes());
        tagged.extend(b"GPS\0");
    }
    let size = u32::try_from(tagged.len() - 8).unwrap();
    tagged[4..8].copy_from_slice(&size.to_le_bytes());
    assert_eq!(compress(&tagged).unwrap().data, ALPHA);
}

#[test]
fn other_files_are_refused() {
    for other in [
        &b"<svg xmlns='http://www.w3.org/2000/svg'/>"[..],
        b"GIF89a\x01\0\x01\0",
        b"%PDF-1.7",
        b"",
        b"RIFF\0\0\0\0WAVE",
    ] {
        assert_eq!(compress(other), Err(PictureError::Type));
    }
}

/// Every cut and every changed byte ends in an answer, never in a panic. The readers take all of
/// them; the slower PNG encoder takes a sample.
#[test]
fn damaged_files_never_panic() {
    type Reader = fn(&[u8]) -> Option<Clean>;
    let files: [(&[u8], Reader); 8] = [
        (SHOT, png::clean),
        (PHOTO, jpeg::clean),
        (PROGRESSIVE, jpeg::clean),
        (LOSSY, webp::clean),
        (LOSSLESS, webp::clean),
        (ALPHA, webp::clean),
        (ANIMATED, webp::clean),
        (FFMPEG, jpeg::clean),
    ];
    for (file, read) in files {
        for end in 0..file.len() {
            let _ = read(&file[..end]);
        }
        for at in 0..file.len() {
            for value in [0x00, 0x01, 0x7F, 0xFF] {
                let mut bad = file.to_vec();
                bad[at] = value;
                let _ = read(&bad);
                if at % 40 == 25 {
                    let _ = compress(&bad);
                }
            }
        }
    }
    for cut in [
        &SHOT[..SHOT.len() / 2],
        &PHOTO[..100],
        &LOSSY[..60],
        &ALPHA[..70],
    ] {
        assert_eq!(compress(cut), Err(PictureError::Broken));
    }
}

/// A chunk with its checksum.
fn chunk(name: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut crc = flate2::Crc::new();
    crc.update(name);
    crc.update(body);
    let mut v = u32::try_from(body.len()).unwrap().to_be_bytes().to_vec();
    v.extend(name);
    v.extend(body);
    v.extend(crc.sum().to_be_bytes());
    v
}

/// `shot.png` with chunks put before its end chunk, which is 12 bytes.
fn shot_with(chunks: &[Vec<u8>]) -> Vec<u8> {
    let (body, end) = SHOT.split_at(SHOT.len() - 12);
    [body, &chunks.concat(), end].concat()
}

#[test]
fn animation_frames_without_an_animation_never_reach_the_encoder() {
    // A frame of a million by a million pixels, which the encoder would make room for.
    let mut frame = vec![0, 0, 0, 0];
    frame.extend(1_000_000u32.to_be_bytes());
    frame.extend(1_000_000u32.to_be_bytes());
    frame.extend([0; 14]);
    let data = [&[0, 0, 0, 1][..], &[0x78, 0x9C, 3, 0, 0, 0, 0, 1]].concat();
    let plain = compress(SHOT).unwrap();
    for extra in [
        vec![chunk(b"fcTL", &frame), chunk(b"fdAT", &data)],
        vec![chunk(b"fcTL", &[0, 0])],
    ] {
        assert_eq!(compress(&shot_with(&extra)).unwrap(), plain);
    }
}

#[test]
fn an_animated_picture_is_refused() {
    assert_eq!(compress(ANIMATED), Err(PictureError::Animated));
    let moving = shot_with(&[chunk(b"acTL", &[0, 0, 0, 1, 0, 0, 0, 0])]);
    assert_eq!(compress(&moving), Err(PictureError::Animated));
}

#[test]
fn a_file_that_does_not_decode_is_refused() {
    // Each file keeps its structure, and only the picture data or a table in it is wrong.
    let mut png = SHOT.to_vec();
    let at = png.windows(4).position(|w| w == b"IDAT").unwrap() + 20;
    png[at] ^= 0xFF;
    assert_eq!(compress(&png), Err(PictureError::Broken), "a bad checksum");
    let short = png_of(100, 100, &[0; 500]);
    assert_eq!(compress(&short), Err(PictureError::Broken), "rows missing");
    for file in [LOSSLESS, LOSSY] {
        let mut webp = file.to_vec();
        for b in &mut webp[30..60] {
            *b = 0xFF;
        }
        assert_eq!(compress(&webp), Err(PictureError::Broken));
    }
    let mut jpeg = PHOTO.to_vec();
    let table = jpeg.windows(2).position(|w| w == [0xFF, 0xC4]).unwrap();
    // A Huffman table that counts more codes than fit.
    jpeg[table + 5..table + 21].fill(0xFF);
    assert_eq!(compress(&jpeg), Err(PictureError::Broken));
}

#[test]
fn jpegs_of_other_programs_are_taken() {
    for (file, name) in [(FFMPEG, "ffmpeg"), (CMYK, "print colours")] {
        let p = compress(file).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!((p.width, p.height), (40, 20), "{name}");
    }
}

#[test]
fn a_jpeg_keeps_only_the_segments_of_its_picture() {
    let with = |extra: &[u8]| [&PHOTO[..2], extra, &PHOTO[2..]].concat();
    let plain = compress(PHOTO).unwrap().data;
    // An extension segment that no program shows.
    let hidden = with(b"\xFF\xF7\0\x07<?php");
    assert_eq!(compress(&hidden).unwrap().data, plain);
    // 0x00 and a restart marker start no segment, after fill bytes too.
    for bytes in [b"\xFF\xFF\0\0\x04ab".as_slice(), b"\xFF\xD0\0\x04ab"] {
        assert_eq!(compress(&with(bytes)), Err(PictureError::Broken));
    }
}

/// Where the frame header of a JPEG starts, and where its first scan ends.
fn frame_and_scan_end(jpeg: &[u8]) -> (usize, usize) {
    let at = |from: usize, marker: u8| {
        let mut pairs = jpeg[from..].windows(2);
        from + pairs.position(|w| w == [0xFF, marker]).unwrap()
    };
    let scan = at(2, 0xDA) + 14;
    let mut rest = jpeg[scan..].windows(2);
    let end = scan + rest.position(|w| w[0] == 0xFF && w[1] > 0).unwrap();
    (at(2, 0xC2), end)
}

#[test]
fn a_second_jpeg_frame_is_refused() {
    // The decoder reads the first frame header, so a small one after the first scan would hide it.
    let (frame, end) = frame_and_scan_end(PROGRESSIVE);
    let mut small = PROGRESSIVE[frame..frame + 19].to_vec();
    small[5..9].copy_from_slice(&[0, 8, 0, 8]);
    let hidden = [&PROGRESSIVE[..end], &small, &PROGRESSIVE[end..]].concat();
    assert_eq!(compress(&hidden), Err(PictureError::Broken));
}

#[test]
fn a_jpeg_in_more_than_one_pass_has_a_lower_limit() {
    // The same frame, whose first scan names one part of the picture.
    let split = |jpeg: &[u8]| {
        let scan = jpeg.windows(2).position(|w| w == [0xFF, 0xDA]).unwrap();
        let one = b"\xFF\xDA\0\x08\x01\x01\0\0\x3F\0\xFF\xD9";
        [&jpeg[..scan], one].concat()
    };
    let limit = |jpeg: &[u8]| jpeg::clean(jpeg).unwrap().megapixels;
    assert_eq!((limit(PHOTO), limit(CMYK)), (25, 25));
    assert_eq!(limit(PROGRESSIVE), 13);
    assert_eq!((limit(&split(PHOTO)), limit(&split(CMYK))), (6, 6));
}

#[test]
fn a_webp_picture_has_the_size_of_its_canvas() {
    let mut large = ALPHA.to_vec();
    let picture = large
        .windows(4)
        .position(|w| w == b"VP8 " || w == b"VP8L")
        .unwrap();
    // The low byte of the width in either kind of header.
    let width = picture + 8 + if large[picture + 3] == b'L' { 1 } else { 6 };
    large[width] ^= 0x40;
    assert_eq!(compress(&large), Err(PictureError::Broken));
}

#[test]
fn a_decoder_must_read_the_size_that_was_checked() {
    type Check = fn(&[u8], u64) -> bool;
    let checks: [(&[u8], Check, u64); 4] = [
        (SHOT, verify::png, 120 * 80),
        (PHOTO, verify::jpeg, 40 * 20),
        (LOSSLESS, verify::webp, 40 * 20),
        (LOSSY, verify::webp, 40 * 20),
    ];
    for (file, check, pixels) in checks {
        assert!(check(file, pixels));
        assert!(!check(file, pixels - 1));
    }
}

#[test]
fn a_picture_that_is_held_whole_has_a_lower_limit() {
    // The size in the frame header of a progressive JPEG: 5 000 by 5 000.
    let mut large = PROGRESSIVE.to_vec();
    let frame = large.windows(2).position(|w| w == [0xFF, 0xC2]).unwrap();
    large[frame + 5..frame + 9].copy_from_slice(&[0x13, 0x88, 0x13, 0x88]);
    assert_eq!(compress(&large), Err(PictureError::TooManyPixels(13)));
}

#[test]
fn a_second_header_is_refused() {
    let mut head = [90_000u32.to_be_bytes(), 90_000u32.to_be_bytes()].concat();
    head.extend([8, 6, 0, 0, 0]);
    let two = shot_with(&[chunk(b"IHDR", &head)]);
    assert_eq!(compress(&two), Err(PictureError::Broken));
}

#[test]
fn a_webp_header_out_of_place_is_refused() {
    for body in [&[][..], &[0; 10]] {
        let mut v = LOSSY.to_vec();
        v.extend(b"VP8X");
        v.extend(u32::try_from(body.len()).unwrap().to_le_bytes());
        v.extend(body);
        assert_eq!(compress(&v), Err(PictureError::Broken));
    }
}
