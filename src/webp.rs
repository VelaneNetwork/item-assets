//! Animated WebP: each frame is encoded lossless by `image`, then the frames are wrapped in the `ANIM`/`ANMF`
//! container by hand, which `image` does not write.

use std::io::Cursor;

use image::ExtendedColorType;
use image::codecs::webp::WebPEncoder;

use crate::anim::Frame;

fn still(frame: &image::RgbaImage) -> Vec<u8> {
    let mut out = Vec::new();
    WebPEncoder::new_lossless(Cursor::new(&mut out))
        .encode(frame.as_raw(), frame.width(), frame.height(), ExtendedColorType::Rgba8)
        .expect("encoding to memory");
    out
}

/// The `VP8L` chunk of a still WebP, header and padding included.
fn bitstream(file: &[u8]) -> &[u8] {
    let mut at = 12;
    while at + 8 <= file.len() {
        let size = u32::from_le_bytes(file[at + 4..at + 8].try_into().unwrap()) as usize;
        let end = (at + 8 + size + (size & 1)).min(file.len());
        if &file[at..at + 4] == b"VP8L" {
            return &file[at..end];
        }
        at = end;
    }
    &[]
}

fn chunk(out: &mut Vec<u8>, name: &[u8; 4], payload: &[u8]) {
    out.extend_from_slice(name);
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(payload);
    if payload.len() % 2 == 1 {
        out.push(0);
    }
}

fn u24(value: u32) -> [u8; 3] {
    let [a, b, c, _] = value.to_le_bytes();
    [a, b, c]
}

/// A WebP of the frames, looping forever. One frame gives a still WebP.
pub fn encode(frames: &[Frame]) -> Vec<u8> {
    let Some(first) = frames.first() else {
        return Vec::new();
    };
    if frames.len() == 1 {
        return still(&first.image);
    }
    let (w, h) = first.image.dimensions();
    let mut body = Vec::new();
    let mut header = vec![0x10 | 0x02, 0, 0, 0];
    header.extend(u24(w - 1));
    header.extend(u24(h - 1));
    chunk(&mut body, b"VP8X", &header);
    chunk(&mut body, b"ANIM", &[0, 0, 0, 0, 0, 0]);
    for frame in frames {
        let encoded = still(&frame.image);
        let mut payload = Vec::new();
        payload.extend(u24(0));
        payload.extend(u24(0));
        payload.extend(u24(frame.image.width() - 1));
        payload.extend(u24(frame.image.height() - 1));
        payload.extend(u24(frame.millis.min(0xff_ffff)));
        // Replace the canvas instead of blending, so transparent pixels clear what the last frame drew.
        payload.push(0x02);
        payload.extend_from_slice(bitstream(&encoded));
        chunk(&mut body, b"ANMF", &payload);
    }
    let mut out = Vec::with_capacity(body.len() + 12);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(body.len() as u32 + 4).to_le_bytes());
    out.extend_from_slice(b"WEBP");
    out.extend(body);
    out
}

#[cfg(test)]
mod tests {
    use image::AnimationDecoder;
    use image::codecs::webp::WebPDecoder;

    use super::*;

    #[test]
    fn frames_survive_a_round_trip() {
        let red = image::RgbaImage::from_pixel(3, 2, image::Rgba([255, 0, 0, 255]));
        let clear = image::RgbaImage::from_pixel(3, 2, image::Rgba([0, 0, 0, 0]));
        let frames = vec![Frame { image: red.clone(), millis: 100 }, Frame { image: clear.clone(), millis: 250 }];
        let file = encode(&frames);
        let decoded: Vec<image::Frame> =
            WebPDecoder::new(Cursor::new(&file)).unwrap().into_frames().collect_frames().unwrap();
        assert_eq!(decoded.len(), 2);
        assert_eq!(decoded[0].buffer(), &red);
        assert_eq!(decoded[1].buffer(), &clear);
        assert_eq!(decoded[1].delay().numer_denom_ms(), (250, 1));
    }

    #[test]
    fn one_frame_is_a_still_webp() {
        let image = image::RgbaImage::from_pixel(4, 4, image::Rgba([1, 2, 3, 255]));
        let file = encode(&[Frame { image: image.clone(), millis: 50 }]);
        assert_eq!(image::load_from_memory(&file).unwrap().to_rgba8(), image);
    }
}
