use crate::image::Image;
use flate2::write::ZlibEncoder;
use flate2::Compression;
use std::io::{Cursor, Write};
use png::{BitDepth, ColorType, Decoder, Transformations};

const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
/// 与 cloud_pxl_doc::MAX_CANVAS_DIM 一致；解码前校验 IHDR，阻断解压炸弹。
pub const MAX_DECODE_DIM: u32 = 4096;

#[derive(Debug)]
pub struct PngEncodeError(pub String);

#[derive(Debug)]
pub struct PngDecodeError(pub String);

/// 存储块（未压缩）PNG 编码。输出字节完全确定，适用于需要逐字节比对的场景。
pub fn encode_png(image: &Image) -> Result<Vec<u8>, PngEncodeError> {
    if image.width == 0 || image.height == 0 {
        return Err(PngEncodeError("empty image".into()));
    }
    if image.pixels.len() != image.width as usize * image.height as usize * 4 {
        return Err(PngEncodeError("pixel buffer size mismatch".into()));
    }

    let mut out = Vec::new();
    out.extend_from_slice(&SIGNATURE);
    write_ihdr(&mut out, image);

    let raw = filtered_rows(image);

    // zlib header 0x78 0x01 followed by stored (uncompressed) deflate blocks:
    // [BFINAL|BTYPE=00][LEN][NLEN][payload].
    let mut idat = Vec::with_capacity(raw.len() + (raw.len() / 0xffff + 1) * 5 + 6);
    idat.extend_from_slice(&[0x78, 0x01]);
    let mut pos = 0usize;
    loop {
        let remaining = raw.len() - pos;
        let len = remaining.min(0xffff);
        let final_block = pos + len == raw.len();
        idat.push(if final_block { 1 } else { 0 });
        idat.extend_from_slice(&(len as u16).to_le_bytes());
        idat.extend_from_slice(&(!(len as u16)).to_le_bytes());
        idat.extend_from_slice(&raw[pos..pos + len]);
        pos += len;
        if final_block {
            break;
        }
    }
    idat.extend_from_slice(&adler32(&raw).to_be_bytes());
    write_chunk(&mut out, b"IDAT", &idat);
    write_chunk(&mut out, b"IEND", &[]);
    Ok(out)
}

/// 压缩 PNG 编码（deflate）。体积小，用于显示、IPC 与文件保存；输出不要求字节确定。
pub fn encode_png_deflate(image: &Image) -> Result<Vec<u8>, PngEncodeError> {
    if image.width == 0 || image.height == 0 {
        return Err(PngEncodeError("empty image".into()));
    }
    if image.pixels.len() != image.width as usize * image.height as usize * 4 {
        return Err(PngEncodeError("pixel buffer size mismatch".into()));
    }
    let mut out = Vec::new();
    out.extend_from_slice(&SIGNATURE);
    write_ihdr(&mut out, image);

    let raw = filtered_rows(image);
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::fast());
    enc.write_all(&raw).map_err(|e| PngEncodeError(e.to_string()))?;
    let idat = enc.finish().map_err(|e| PngEncodeError(e.to_string()))?;
    write_chunk(&mut out, b"IDAT", &idat);
    write_chunk(&mut out, b"IEND", &[]);
    Ok(out)
}

fn write_ihdr(out: &mut Vec<u8>, image: &Image) {
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&image.width.to_be_bytes());
    ihdr.extend_from_slice(&image.height.to_be_bytes());
    // bit depth 8, color type 6 (RGBA), compression 0, filter 0, interlace 0
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    write_chunk(out, b"IHDR", &ihdr);
}

/// Prepend filter-type 0 to each scanline (required input for zlib).
fn filtered_rows(image: &Image) -> Vec<u8> {
    let stride = image.width as usize * 4;
    let mut raw = Vec::with_capacity((stride + 1) * image.height as usize);
    for y in 0..image.height as usize {
        raw.push(0);
        raw.extend_from_slice(&image.pixels[y * stride..(y + 1) * stride]);
    }
    raw
}

/// 使用成熟的 `png` crate 解码，支持索引色/16-bit/隔行/tRNS 等全部常见格式。
/// 通过 `Limits` 与解码后的尺寸校验阻断解压炸弹。
pub fn decode_png(data: &[u8]) -> Result<Image, PngDecodeError> {
    if data.len() < 8 || data[..8] != SIGNATURE {
        return Err(PngDecodeError("bad signature".into()));
    }
    let mut decoder = Decoder::new(Cursor::new(data));
    // 统一为 8-bit：调色板→RGB(A)、子字节灰度→8-bit、tRNS→alpha、16-bit→8-bit。
    decoder.set_transformations(Transformations::normalize_to_color8());
    // 内存上限：足以容纳 4096x4096 RGBA，同时拦截恶意超大解压输出。
    decoder.set_limits(png::Limits { bytes: 256 * 1024 * 1024 });
    let mut reader = decoder
        .read_info()
        .map_err(|e| PngDecodeError(format!("png: {e}")))?;

    let (width, height) = {
        let info = reader.info();
        (info.width, info.height)
    };
    if width == 0 || height == 0 {
        return Err(PngDecodeError("empty image".into()));
    }
    if width > MAX_DECODE_DIM || height > MAX_DECODE_DIM {
        return Err(PngDecodeError("image dimension exceeds limit".into()));
    }

    let mut buf = vec![0u8; reader.output_buffer_size()];
    let out = reader
        .next_frame(&mut buf)
        .map_err(|e| PngDecodeError(format!("png: {e}")))?;
    if out.bit_depth != BitDepth::Eight {
        return Err(PngDecodeError(format!(
            "unsupported output bit depth {:?}",
            out.bit_depth
        )));
    }

    let channels = match out.color_type {
        ColorType::Grayscale => 1usize,
        ColorType::GrayscaleAlpha => 2,
        ColorType::Rgb => 3,
        ColorType::Rgba => 4,
        ColorType::Indexed => {
            // normalize_to_color8 的 EXPAND 会展开调色板，不应到达这里。
            return Err(PngDecodeError("unsupported indexed output".into()));
        }
    };
    let px_count = width as usize * height as usize;
    let n = out.buffer_size().min(buf.len()).min(px_count * channels);
    if n < px_count * channels {
        return Err(PngDecodeError("truncated pixel data".into()));
    }
    let data = &buf[..n];
    let mut pixels = Vec::with_capacity(px_count * 4);
    match channels {
        4 => pixels.extend_from_slice(data),
        3 => {
            for px in data.chunks_exact(3) {
                pixels.extend_from_slice(&[px[0], px[1], px[2], 255]);
            }
        }
        2 => {
            for px in data.chunks_exact(2) {
                pixels.extend_from_slice(&[px[0], px[0], px[0], px[1]]);
            }
        }
        1 => {
            for &g in data {
                pixels.extend_from_slice(&[g, g, g, 255]);
            }
        }
        _ => unreachable!("channels validated above"),
    }
    Ok(Image::from_rgba(width, height, pixels))
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xffff_ffff;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn adler32(data: &[u8]) -> u32 {
    let mut a = 1u32;
    let mut b = 0u32;
    for &byte in data {
        a = (a + byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn write_chunk(out: &mut Vec<u8>, ctype: &[u8; 4], body: &[u8]) {
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    out.extend_from_slice(ctype);
    out.extend_from_slice(body);
    let mut crc_input = Vec::with_capacity(4 + body.len());
    crc_input.extend_from_slice(ctype);
    crc_input.extend_from_slice(body);
    out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
}

/// Convenience used by tests and tools: decode then re-encode must keep pixels identical.
pub fn round_trip(image: &Image) -> Result<Image, PngDecodeError> {
    let bytes = encode_png(image).map_err(|e| PngDecodeError(e.0))?;
    decode_png(&bytes)
}
