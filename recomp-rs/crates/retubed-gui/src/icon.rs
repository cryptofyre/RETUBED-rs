use eframe::egui::IconData;
use std::io::Cursor;

const ICO_BYTES: &[u8] = include_bytes!("../../../installer/retubed.ico");
const PNG_SIG: &[u8; 4] = b"\x89PNG";

/// Decode the embedded RETUBED hotdog icon to RGBA8 for the runtime window/taskbar.
pub fn load_app_icon() -> Option<IconData> {
    if ICO_BYTES.len() < 6 {
        return None;
    }
    let reserved = u16::from_le_bytes([ICO_BYTES[0], ICO_BYTES[1]]);
    let icon_type = u16::from_le_bytes([ICO_BYTES[2], ICO_BYTES[3]]);
    let count = u16::from_le_bytes([ICO_BYTES[4], ICO_BYTES[5]]) as usize;
    if reserved != 0 || icon_type != 1 || count == 0 || ICO_BYTES.len() < 6 + count * 16 {
        return None;
    }

    let mut chosen: Option<(u32, &[u8])> = None;
    for i in 0..count {
        let off = 6 + i * 16;
        let w = if ICO_BYTES[off] == 0 {
            256u32
        } else {
            ICO_BYTES[off] as u32
        };
        let size = u32::from_le_bytes([
            ICO_BYTES[off + 8],
            ICO_BYTES[off + 9],
            ICO_BYTES[off + 10],
            ICO_BYTES[off + 11],
        ]) as usize;
        let img_off = u32::from_le_bytes([
            ICO_BYTES[off + 12],
            ICO_BYTES[off + 13],
            ICO_BYTES[off + 14],
            ICO_BYTES[off + 15],
        ]) as usize;
        let Some(end) = img_off.checked_add(size) else {
            continue;
        };
        if end > ICO_BYTES.len() || size < 4 || &ICO_BYTES[img_off..img_off + 4] != PNG_SIG {
            continue;
        }
        let slice = &ICO_BYTES[img_off..end];
        if w == 64 {
            chosen = Some((w, slice));
            break;
        }
        match chosen {
            Some((best_w, _)) if best_w >= w => {}
            _ if w <= 256 => chosen = Some((w, slice)),
            _ => {}
        }
    }

    let (_, png_bytes) = chosen?;
    decode_png_rgba(png_bytes)
}

fn decode_png_rgba(bytes: &[u8]) -> Option<IconData> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().ok()?;
    let buf_size = reader.output_buffer_size()?;
    let mut buf = vec![0u8; buf_size];
    let info = reader.next_frame(&mut buf).ok()?;
    let raw = &buf[..info.buffer_size()];
    let pixels = (info.width as usize).checked_mul(info.height as usize)?;
    let rgba = match info.color_type {
        png::ColorType::Rgba => raw.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity(pixels * 4);
            for chunk in raw.chunks_exact(3) {
                out.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
            }
            out
        }
        png::ColorType::GrayscaleAlpha => {
            let mut out = Vec::with_capacity(pixels * 4);
            for chunk in raw.chunks_exact(2) {
                out.extend_from_slice(&[chunk[0], chunk[0], chunk[0], chunk[1]]);
            }
            out
        }
        png::ColorType::Grayscale => {
            let mut out = Vec::with_capacity(pixels * 4);
            for &g in raw {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
        png::ColorType::Indexed => return None,
    };
    if rgba.len() != pixels * 4 {
        return None;
    }
    Some(IconData {
        rgba,
        width: info.width,
        height: info.height,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_decodes_valid_rgba() {
        let icon = load_app_icon().expect("embedded retubed.ico should decode");
        assert!(icon.width >= 32, "expected icon width >= 32, got {}", icon.width);
        assert!(icon.height >= 32, "expected icon height >= 32, got {}", icon.height);
        assert_eq!(icon.rgba.len(), (icon.width * icon.height * 4) as usize);
    }
}
