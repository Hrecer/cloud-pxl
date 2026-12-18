use cloud_pxl_core::{decode_png, encode_png, encode_png_deflate, round_trip, Color, Image};
use std::path::PathBuf;

fn fixture_png() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/new16.png")
}

#[test]
fn round_trip_preserves_pixels() {
    let mut img = Image::new(7, 5, Color::opaque(255, 0, 0));
    img.set(3, 2, Color::new(10, 20, 30, 128));
    img.set(0, 0, Color::TRANSPARENT);
    let out = round_trip(&img).unwrap();
    assert_eq!(out, img);
}

#[test]
fn ihdr_format() {
    let img = Image::new(16, 16, Color::TRANSPARENT);
    let bytes = encode_png(&img).unwrap();
    assert_eq!(&bytes[12..16], b"IHDR");
    let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    assert_eq!((w, h), (16, 16));
    // bit depth 8, color type 6 (RGBA), compression 0, filter 0, interlace 0
    assert_eq!(&bytes[24..29], &[8, 6, 0, 0, 0]);
}

#[test]
fn encodes_reference_png_bytes() {
    let path = fixture_png();
    if !path.exists() {
        panic!("fixture missing: {}", path.display());
    }
    let img = Image::new(16, 16, Color::TRANSPARENT);
    let bytes = encode_png(&img).unwrap();
    let reference = std::fs::read(&path).unwrap();
    assert_eq!(bytes, reference);
}

#[test]
fn decodes_reference_png() {
    let path = fixture_png();
    if !path.exists() {
        panic!("fixture missing: {}", path.display());
    }
    let img = decode_png(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!((img.width, img.height), (16, 16));
    for y in 0..16 {
        for x in 0..16 {
            assert_eq!(img.get(x, y), Some(Color::TRANSPARENT));
        }
    }
}

#[test]
fn decode_rejects_garbage() {
    assert!(decode_png(b"not a png").is_err());
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xffff_ffff;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

#[test]
fn decode_rejects_oversized_ihdr_before_inflate() {
    let img = Image::new(1, 1, Color::TRANSPARENT);
    let mut bytes = encode_png(&img).unwrap();
    // IHDR 位于签名之后（8 签名 + 4 长度 + 4 类型）；把宽高改成 65535（>4096 上限），
    // IDAT 仍是 1x1 的。改后重算 IHDR CRC，确保测的是维度检查而非 CRC 检查。
    bytes[16..20].copy_from_slice(&65535u32.to_be_bytes());
    bytes[20..24].copy_from_slice(&65535u32.to_be_bytes());
    let crc = crc32(&bytes[12..29]); // IHDR type + body
    bytes[29..33].copy_from_slice(&crc.to_be_bytes());
    let err = decode_png(&bytes).err().expect("oversized PNG must be rejected");
    assert!(err.0.contains("dimension"), "{}", err.0);
}

#[test]
fn decode_rejects_bad_chunk_crc() {
    let img = Image::new(1, 1, Color::TRANSPARENT);
    let mut bytes = encode_png(&img).unwrap();
    bytes[29] ^= 0xff; // 破坏 IHDR CRC
    // 交给 png crate 解码，坏 CRC 必须被拒绝（不限定具体错误文案）。
    assert!(decode_png(&bytes).is_err(), "bad CRC must be rejected");
}

#[test]
fn deflate_encoder_round_trips_and_compresses() {
    // 大块同色（像素画常见）应被显著压缩，且能往返还原。
    let img = Image::new(128, 128, Color::opaque(10, 20, 30));
    let stored = encode_png(&img).unwrap();
    let deflated = encode_png_deflate(&img).unwrap();
    assert!(
        deflated.len() < stored.len() / 4,
        "deflate should compress uniform image: {} vs {}",
        deflated.len(),
        stored.len()
    );
    assert_eq!(decode_png(&deflated).unwrap(), img);
}

#[test]
fn deflate_encoder_round_trips_gradient() {
    let mut img = Image::new(37, 21, Color::TRANSPARENT);
    for y in 0..21 {
        for x in 0..37 {
            img.set(x, y, Color::new((x * 7) as u8, (y * 11) as u8, (x ^ y) as u8, if (x + y) % 3 == 0 { 128 } else { 255 }));
        }
    }
    let deflated = encode_png_deflate(&img).unwrap();
    assert_eq!(decode_png(&deflated).unwrap(), img);
}
