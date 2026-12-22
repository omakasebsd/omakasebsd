const LETTERS: [[u8; 5]; 26] = [
    [126, 9, 9, 9, 126],
    [127, 73, 73, 73, 54],
    [62, 65, 65, 65, 34],
    [127, 65, 65, 34, 28],
    [127, 73, 73, 73, 65],
    [127, 9, 9, 9, 1],
    [62, 65, 73, 73, 122],
    [127, 8, 8, 8, 127],
    [65, 65, 127, 65, 65],
    [32, 64, 65, 63, 1],
    [127, 8, 20, 34, 65],
    [127, 64, 64, 64, 64],
    [127, 2, 12, 2, 127],
    [127, 4, 8, 16, 127],
    [62, 65, 65, 65, 62],
    [127, 9, 9, 9, 6],
    [62, 65, 81, 33, 94],
    [127, 9, 25, 41, 70],
    [38, 73, 73, 73, 50],
    [1, 1, 127, 1, 1],
    [63, 64, 64, 64, 63],
    [31, 32, 64, 32, 31],
    [127, 32, 24, 32, 127],
    [99, 20, 8, 20, 99],
    [3, 4, 120, 4, 3],
    [97, 81, 73, 69, 67],
];

fn glyph(byte: u8) -> [u8; 5] {
    match byte.to_ascii_uppercase() {
        letter @ b'A'..=b'Z' => LETTERS[(letter - b'A') as usize],
        b'0' => [62, 81, 73, 69, 62],
        b'1' => [0, 66, 127, 64, 0],
        b'2' => [98, 81, 73, 73, 70],
        b'3' => [33, 65, 69, 75, 49],
        b'4' => [24, 20, 18, 127, 16],
        b'5' => [39, 69, 69, 69, 57],
        b'6' => [62, 73, 73, 73, 50],
        b'7' => [1, 113, 9, 5, 3],
        b'8' => [54, 73, 73, 73, 54],
        b'9' => [38, 73, 73, 73, 62],
        b' ' => [0; 5],
        b'.' => [0, 96, 96, 0, 0],
        b'/' => [32, 16, 8, 4, 2],
        b':' => [0, 54, 54, 0, 0],
        b',' => [0, 64, 48, 0, 0],
        b'-' => [8; 5],
        b'_' => [64; 5],
        b'=' => [20; 5],
        b'|' => [0, 0, 127, 0, 0],
        b'(' => [0, 28, 34, 65, 0],
        b')' => [0, 65, 34, 28, 0],
        _ => [2, 1, 81, 9, 6],
    }
}

fn scale(width: usize, height: usize, lines: &[&str]) -> usize {
    let columns = lines
        .iter()
        .map(|line| line.len())
        .max()
        .unwrap_or(0)
        .max(36);
    (width / (6 * columns + 12)).min(height / (11 * lines.len() + 8))
}

#[cfg(target_os = "uefi")]
pub fn show(lines: &[&str], center_lines: bool) -> uefi::Result {
    use uefi::boot::{self, OpenProtocolAttributes, OpenProtocolParams};
    use uefi::proto::console::gop::{BltOp, BltPixel, GraphicsOutput};
    use uefi::{Handle, Status};

    let table = uefi::table::system_table_raw().ok_or(Status::UNSUPPORTED)?;
    let console = unsafe { Handle::from_ptr(table.as_ref().stdout_handle) };
    let open = |handle| unsafe {
        boot::open_protocol::<GraphicsOutput>(
            OpenProtocolParams {
                handle,
                agent: boot::image_handle(),
                controller: None,
            },
            OpenProtocolAttributes::GetProtocol,
        )
    };
    let mut graphics = match console.and_then(|handle| open(handle).ok()) {
        Some(graphics) => graphics,
        None => open(boot::get_handle_for_protocol::<GraphicsOutput>()?)?,
    };
    let (width, height) = graphics.current_mode_info().resolution();
    let size = scale(width, height, lines);
    if size < 2 {
        return Err(Status::UNSUPPORTED.into());
    }
    graphics.blt(BltOp::VideoFill {
        color: BltPixel::new(0, 0, 0),
        dest: (0, 0),
        dims: (width, height),
    })?;
    let top = (height - 11 * size * lines.len()) / 2;
    let longest = lines.iter().map(|line| line.len()).max().unwrap_or(0);
    for (row, line) in lines.iter().enumerate() {
        let columns = if center_lines { line.len() } else { longest };
        let left = (width - 6 * size * columns) / 2;
        for (index, byte) in line.bytes().enumerate() {
            for (column, bits) in glyph(byte).into_iter().enumerate() {
                let mut remaining = bits;
                while remaining != 0 {
                    let start = remaining.trailing_zeros() as usize;
                    let count = (remaining >> start).trailing_ones() as usize;
                    graphics.blt(BltOp::VideoFill {
                        color: BltPixel::new(255, 255, 255),
                        dest: (
                            left + (6 * index + column) * size,
                            top + (11 * row + start) * size,
                        ),
                        dims: (size, count * size),
                    })?;
                    remaining &= u8::MAX << (start + count);
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_fits_and_scales_with_resolution() {
        let lines = ["CTAP2 channel established"; 5];
        assert_eq!(scale(1920, 1080, &lines), 8);
        assert_eq!(scale(3840, 2160, &lines), 16);
        assert_eq!(scale(640, 480, &lines), 2);
        assert_eq!(scale(1366, 768, &["A".repeat(52).as_str(); 13]), 4);
        assert_eq!(scale(1920, 1080, &["0".repeat(67).as_str(); 18]), 4);
        assert!(scale(1920, 100, &lines) < 2);
        assert!(scale(1920, 1080, &[&"A".repeat(60)]) < 8);
    }

    #[test]
    fn glyphs_fit_seven_rows() {
        for byte in 0..=255 {
            assert!(glyph(byte).iter().all(|column| *column < 128));
        }
        for &byte in b":,-_=|()" {
            assert_ne!(glyph(byte), glyph(b'?'));
        }
        assert_eq!(glyph(b'a'), glyph(b'A'));
        for digit in b'0'..=b'9' {
            assert_ne!(glyph(digit), glyph(b'?'));
        }
    }
}
