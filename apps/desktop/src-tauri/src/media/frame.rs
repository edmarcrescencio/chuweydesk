//! Raw frame handling: BGRA frames from capture, cursor overlay and downscaling.

/// A captured image, tightly packed BGRA (stride == width * 4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub width: usize,
    pub height: usize,
    pub data: Vec<u8>,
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

    /// Halves both dimensions with a 2×2 box filter (cheap, good for text).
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

    /// Downscales by halving until the width fits `max_width`.
    pub fn fit_width(self, max_width: usize) -> Frame {
        let mut f = self;
        while f.width > max_width && f.width >= 4 && f.height >= 4 {
            f = f.downscale_half();
        }
        f
    }

    /// Draws a standard arrow pointer with its tip at (x, y). Desktop Duplication frames
    /// don't include the cursor, and the viewer needs to see where it is.
    pub fn draw_cursor(&mut self, x: i32, y: i32) {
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
                self.data[i..i + 4].copy_from_slice(&color);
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
        // 2×2 image stored with 12-byte rows (4 bytes padding).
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
        // Top-left 2×2 block: two white pixels → mid grey after averaging.
        f.data[0..4].copy_from_slice(&[255, 255, 255, 255]);
        f.data[16..20].copy_from_slice(&[255, 255, 255, 255]);
        let d = f.downscale_half();
        assert_eq!((d.width, d.height), (2, 1));
        assert_eq!(&d.data[0..4], &[128, 128, 128, 255]);
        assert_eq!(&d.data[4..8], &[0, 0, 0, 255]);
    }

    #[test]
    fn fit_width_halves_until_it_fits() {
        assert_eq!(solid(3840, 2160, [0; 4]).fit_width(1920).width, 1920);
        assert_eq!(solid(3840, 2160, [0; 4]).fit_width(1280).width, 960);
        assert_eq!(solid(1920, 1080, [0; 4]).fit_width(1920).width, 1920);
    }

    #[test]
    fn cursor_is_clipped_at_edges() {
        let mut f = solid(10, 10, [9, 9, 9, 255]);
        f.draw_cursor(8, 8); // mostly off-screen: must not panic
        f.draw_cursor(-3, -3);
        f.draw_cursor(0, 0);
        assert_eq!(&f.data[0..4], &[0, 0, 0, 255]); // tip outline at (0,0)
    }
}

/// Converts tightly packed BGRA to NV12 (Y plane, then interleaved UV at half
/// resolution), BT.601 limited range — the input format hardware H.264 encoders take.
/// `width` and `height` must be even. `out` is resized to `width * height * 3 / 2`.
pub fn bgra_to_nv12(frame: &Frame, out: &mut Vec<u8>) {
    let (w, h) = (frame.width, frame.height);
    debug_assert!(w % 2 == 0 && h % 2 == 0, "NV12 needs even dimensions");
    out.resize(w * h * 3 / 2, 0);
    let (y_plane, uv_plane) = out.split_at_mut(w * h);
    let src = &frame.data;

    for y in 0..h {
        let row = &src[y * w * 4..(y + 1) * w * 4];
        let dst = &mut y_plane[y * w..(y + 1) * w];
        for (x, px) in row.chunks_exact(4).enumerate() {
            let (b, g, r) = (px[0] as i32, px[1] as i32, px[2] as i32);
            dst[x] = (((66 * r + 129 * g + 25 * b + 128) >> 8) + 16) as u8;
        }
    }
    for cy in 0..h / 2 {
        let r0 = &src[(2 * cy) * w * 4..];
        let r1 = &src[(2 * cy + 1) * w * 4..];
        let dst = &mut uv_plane[cy * w..(cy + 1) * w];
        for cx in 0..w / 2 {
            let i = cx * 8;
            let avg = |c: usize| (r0[i + c] as i32 + r0[i + 4 + c] as i32 + r1[i + c] as i32 + r1[i + 4 + c] as i32 + 2) / 4;
            let (b, g, r) = (avg(0), avg(1), avg(2));
            dst[2 * cx] = (((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128) as u8;
            dst[2 * cx + 1] = (((112 * r - 94 * g - 18 * b + 128) >> 8) + 128) as u8;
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
