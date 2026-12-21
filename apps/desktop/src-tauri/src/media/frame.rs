//! Raw frame handling: BGRA frames from capture, zero-copy cursor overlay, bilinear
//! downscaling, and single-pass fused BGRA → NV12 conversion.

/// A captured image, tightly packed BGRA (stride == width * 4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub width: usize,
    pub height: usize,
    pub data: Vec<u8>,
}

/// Saved pixels under the 12×19 cursor so the pipeline can draw and restore the cursor
/// in-place without cloning an 8+ MB frame on every tick.
pub struct CursorBackup {
    x: i32,
    y: i32,
    saved: Vec<(usize, [u8; 4])>,
}

impl Frame {
    pub fn new(width: usize, height: usize) -> Self {
        Self { width, height, data: vec![0; width * height * 4] }
    }

    /// Copies rows out of a mapped texture whose row pitch may exceed width * 4.
    pub fn from_pitched(width: usize, height: usize, pitch: usize, src: &[u8]) -> Self {
        let row = width * 4;
        let mut data = Vec::with_capacity(row * height);
        for y in 0..height {
            data.extend_from_slice(&src[y * pitch..y * pitch + row]);
        }
        Self { width, height, data }
    }

    /// H.264 with 4:2:0 chroma needs even dimensions: drop a trailing odd row/column.
    pub fn crop_to_even(self) -> Self {
        let (w, h) = (self.width & !1, self.height & !1);
        if w == self.width && h == self.height {
            return self;
        }
        let mut out = Frame::new(w, h);
        for y in 0..h {
            let src = &self.data[y * self.width * 4..y * self.width * 4 + w * 4];
            out.data[y * w * 4..(y + 1) * w * 4].copy_from_slice(src);
        }
        out
    }

    /// Halves both dimensions with a 2×2 box filter (fast path for 2:1 downscales like 4K → 1080p).
    pub fn downscale_half(&self) -> Frame {
        let (w, h) = (self.width / 2, self.height / 2);
        let mut out = Frame::new(w, h);
        let stride = self.width * 4;
        for y in 0..h {
            let r0 = &self.data[(2 * y) * stride..];
            let r1 = &self.data[(2 * y + 1) * stride..];
            let dst = &mut out.data[y * w * 4..(y + 1) * w * 4];
            for x in 0..w {
                for c in 0..4 {
                    let i = 8 * x + c;
                    let sum = r0[i] as u16 + r0[i + 4] as u16 + r1[i] as u16 + r1[i + 4] as u16;
                    dst[4 * x + c] = ((sum + 2) / 4) as u8;
                }
            }
        }
        out
    }

    /// Bilinear downscale to an exact even target width while preserving aspect ratio.
    /// Avoids the harsh power-of-2 drop (e.g. 2560×1440 → 1920×1080 instead of 1280×720).
    pub fn downscale_bilinear(&self, target_width: usize) -> Frame {
        let dst_w = (target_width & !1).max(2);
        let dst_h = (((self.height as u64 * dst_w as u64) / self.width.max(1) as u64) as usize & !1).max(2);
        let mut out = Frame::new(dst_w, dst_h);

        let src_w = self.width;
        let src_h = self.height;
        let x_scale = ((src_w as u64) << 16) / dst_w as u64;
        let y_scale = ((src_h as u64) << 16) / dst_h as u64;
        let max_sx = src_w - 1;
        let max_sy = src_h - 1;

        for dy in 0..dst_h {
            let sy_fp = dy as u64 * y_scale;
            let sy0 = (sy_fp >> 16) as usize;
            let sy1 = (sy0 + 1).min(max_sy);
            let fy = ((sy_fp & 0xffff) >> 8) as u32; // 0..255
            let iy = 256 - fy;
            let row0 = &self.data[sy0 * src_w * 4..(sy0 + 1) * src_w * 4];
            let row1 = &self.data[sy1 * src_w * 4..(sy1 + 1) * src_w * 4];
            let dst = &mut out.data[dy * dst_w * 4..(dy + 1) * dst_w * 4];

            for dx in 0..dst_w {
                let sx_fp = dx as u64 * x_scale;
                let sx0 = (sx_fp >> 16) as usize;
                let sx1 = (sx0 + 1).min(max_sx);
                let fx = ((sx_fp & 0xffff) >> 8) as u32;
                let ix = 256 - fx;

                let w00 = ix * iy;
                let w10 = fx * iy;
                let w01 = ix * fy;
                let w11 = fx * fy;

                let i0 = sx0 * 4;
                let i1 = sx1 * 4;
                let o = dx * 4;
                for c in 0..3 {
                    let v = row0[i0 + c] as u32 * w00
                        + row0[i1 + c] as u32 * w10
                        + row1[i0 + c] as u32 * w01
                        + row1[i1 + c] as u32 * w11;
                    dst[o + c] = ((v + 32768) >> 16) as u8;
                }
                dst[o + 3] = 255;
            }
        }
        out
    }

    /// Downscales smoothly to fit `max_width` while keeping maximum sharpness.
    /// Uses fast 2×2 box halving when width >= 2× target, then bilinear to exact `max_width`.
    pub fn fit_width(self, max_width: usize) -> Frame {
        let mut f = self;
        while f.width >= max_width.saturating_mul(2) && f.width >= 4 && f.height >= 4 {
            f = f.downscale_half();
        }
        if f.width > max_width && max_width >= 2 {
            f = f.downscale_bilinear(max_width);
        }
        f
    }

    /// Draws a standard arrow pointer with its tip at (x, y).
    pub fn draw_cursor(&mut self, x: i32, y: i32) {
        let _ = self.draw_cursor_with_backup(x, y);
    }

    /// Draws the cursor in-place and returns the overwritten pixels so [`Self::restore_cursor`]
    /// can undo it without cloning the full frame buffer.
    pub fn draw_cursor_with_backup(&mut self, x: i32, y: i32) -> CursorBackup {
        let mut saved = Vec::with_capacity(140);
        for (dy, row) in CURSOR.iter().enumerate() {
            for (dx, px) in row.bytes().enumerate() {
                let color = match px {
                    b'#' => [0u8, 0, 0, 255],
                    b'.' => [255u8, 255, 255, 255],
                    _ => continue,
                };
                let (px, py) = (x + dx as i32, y + dy as i32);
                if px < 0 || py < 0 || px as usize >= self.width || py as usize >= self.height {
                    continue;
                }
                let i = (py as usize * self.width + px as usize) * 4;
                let prev = [self.data[i], self.data[i + 1], self.data[i + 2], self.data[i + 3]];
                saved.push((i, prev));
                self.data[i..i + 4].copy_from_slice(&color);
            }
        }
        CursorBackup { x, y, saved }
    }

    pub fn restore_cursor(&mut self, backup: CursorBackup) {
        let _ = (backup.x, backup.y);
        for (i, prev) in backup.saved {
            if i + 4 <= self.data.len() {
                self.data[i..i + 4].copy_from_slice(&prev);
            }
        }
    }
}

/// 12×19 arrow: `#` outline, `.` fill, space transparent.
const CURSOR: [&str; 19] = [
    "#           ",
    "##          ",
    "#.#         ",
    "#..#        ",
    "#...#       ",
    "#....#      ",
    "#.....#     ",
    "#......#    ",
    "#.......#   ",
    "#........#  ",
    "#.........# ",
    "#......#####",
    "#...#..#    ",
    "#..# #..#   ",
    "#.#  #..#   ",
    "##    #..#  ",
    "#     #..#  ",
    "       #..# ",
    "       ###  ",
];

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: usize, h: usize, bgra: [u8; 4]) -> Frame {
        Frame { width: w, height: h, data: bgra.repeat(w * h) }
    }

    #[test]
    fn copies_pitched_rows() {
        let src: Vec<u8> = (0..24).collect();
        let f = Frame::from_pitched(2, 2, 12, &src);
        assert_eq!(f.data, [0, 1, 2, 3, 4, 5, 6, 7, 12, 13, 14, 15, 16, 17, 18, 19]);
    }

    #[test]
    fn crops_odd_dimensions() {
        let f = solid(5, 3, [1, 2, 3, 4]).crop_to_even();
        assert_eq!((f.width, f.height, f.data.len()), (4, 2, 32));
    }

    #[test]
    fn downscale_averages_blocks() {
        let mut f = solid(4, 2, [0, 0, 0, 255]);
        f.data[0..4].copy_from_slice(&[255, 255, 255, 255]);
        f.data[16..20].copy_from_slice(&[255, 255, 255, 255]);
        let d = f.downscale_half();
        assert_eq!((d.width, d.height), (2, 1));
        assert_eq!(&d.data[0..4], &[128, 128, 128, 255]);
        assert_eq!(&d.data[4..8], &[0, 0, 0, 255]);
    }

    #[test]
    fn fit_width_preserves_target_resolution() {
        assert_eq!(solid(3840, 2160, [0; 4]).fit_width(1920).width, 1920);
        // 2560x1440 scales cleanly to 1920x1080 instead of dropping to 1280x720.
        let qhd = solid(2560, 1440, [0; 4]).fit_width(1920);
        assert_eq!((qhd.width, qhd.height), (1920, 1080));
        // 1920x1080 scales cleanly to 1280x720 instead of dropping to 960x540.
        let fhd = solid(1920, 1080, [0; 4]).fit_width(1280);
        assert_eq!((fhd.width, fhd.height), (1280, 720));
        assert_eq!(solid(1920, 1080, [0; 4]).fit_width(1920).width, 1920);
    }

    #[test]
    fn cursor_is_clipped_at_edges_and_restores_cleanly() {
        let orig = solid(10, 10, [9, 9, 9, 255]);
        let mut f = orig.clone();
        let b1 = f.draw_cursor_with_backup(8, 8);
        f.restore_cursor(b1);
        assert_eq!(f.data, orig.data);

        f.draw_cursor(-3, -3);
        f.draw_cursor(0, 0);
        assert_eq!(&f.data[0..4], &[0, 0, 0, 255]);
    }
}

/// Single-pass fused BGRA → NV12 conversion (BT.601 limited range).
/// Processes 2 rows at a time so each BGRA pixel is read from RAM exactly once,
/// computing all 4 luma (Y) samples and the averaged UV chroma pair while in registers.
pub fn bgra_to_nv12(frame: &Frame, out: &mut Vec<u8>) {
    let (w, h) = (frame.width, frame.height);
    debug_assert!(w % 2 == 0 && h % 2 == 0, "NV12 needs even dimensions");
    out.resize(w * h * 3 / 2, 0);
    let (y_plane, uv_plane) = out.split_at_mut(w * h);
    let src = &frame.data;
    let stride = w * 4;

    for cy in 0..h / 2 {
        let y0 = 2 * cy;
        let y1 = y0 + 1;
        let r0 = &src[y0 * stride..(y0 + 1) * stride];
        let r1 = &src[y1 * stride..(y1 + 1) * stride];
        let (y_row0, y_rest) = y_plane[y0 * w..(y1 + 1) * w].split_at_mut(w);
        let y_row1 = &mut y_rest[..w];
        let uv_row = &mut uv_plane[cy * w..(cy + 1) * w];

        for cx in 0..w / 2 {
            let x0 = 2 * cx;
            let i0 = x0 * 4;

            let (b00, g00, r00) = (r0[i0] as i32, r0[i0 + 1] as i32, r0[i0 + 2] as i32);
            let (b01, g01, r01) = (r0[i0 + 4] as i32, r0[i0 + 5] as i32, r0[i0 + 6] as i32);
            let (b10, g10, r10) = (r1[i0] as i32, r1[i0 + 1] as i32, r1[i0 + 2] as i32);
            let (b11, g11, r11) = (r1[i0 + 4] as i32, r1[i0 + 5] as i32, r1[i0 + 6] as i32);

            y_row0[x0] = (((66 * r00 + 129 * g00 + 25 * b00 + 128) >> 8) + 16) as u8;
            y_row0[x0 + 1] = (((66 * r01 + 129 * g01 + 25 * b01 + 128) >> 8) + 16) as u8;
            y_row1[x0] = (((66 * r10 + 129 * g10 + 25 * b10 + 128) >> 8) + 16) as u8;
            y_row1[x0 + 1] = (((66 * r11 + 129 * g11 + 25 * b11 + 128) >> 8) + 16) as u8;

            let b = (b00 + b01 + b10 + b11 + 2) >> 2;
            let g = (g00 + g01 + g10 + g11 + 2) >> 2;
            let r = (r00 + r01 + r10 + r11 + 2) >> 2;

            uv_row[x0] = (((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128) as u8;
            uv_row[x0 + 1] = (((112 * r - 94 * g - 18 * b + 128) >> 8) + 128) as u8;
        }
    }
}

#[cfg(test)]
mod nv12_tests {
    use super::*;

    fn solid(w: usize, h: usize, bgra: [u8; 4]) -> Frame {
        Frame { width: w, height: h, data: bgra.repeat(w * h) }
    }

    #[test]
    fn converts_reference_colours_to_limited_range() {
        let mut out = Vec::new();
        bgra_to_nv12(&solid(4, 2, [255, 255, 255, 255]), &mut out);
        assert_eq!(out.len(), 12);
        assert!(out[..8].iter().all(|&y| y == 235), "white Y");
        assert!(out[8..].iter().all(|&c| c == 128), "white is grey in chroma");

        bgra_to_nv12(&solid(4, 2, [0, 0, 0, 255]), &mut out);
        assert!(out[..8].iter().all(|&y| y == 16), "black Y");

        bgra_to_nv12(&solid(2, 2, [0, 0, 255, 255]), &mut out); // pure red
        assert_eq!(out[0], 82);
        assert_eq!((out[4], out[5]), (90, 240), "red U/V");
    }

    #[test]
    fn chroma_is_averaged_over_two_by_two_blocks() {
        let mut f = solid(2, 2, [0, 0, 0, 255]);
        f.data[0..4].copy_from_slice(&[255, 0, 0, 255]); // one blue pixel of four
        let mut out = Vec::new();
        bgra_to_nv12(&f, &mut out);
        assert!(out[4] > 128 && out[4] < 160, "U nudged towards blue: {}", out[4]);
    }
}
