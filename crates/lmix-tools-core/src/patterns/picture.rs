//! The still part of every test picture, drawn straight as UYVY: so a bar
//! has exactly the code values the standard gives it.

use super::Pattern;

/// HD and larger is BT.709, everything below BT.601.
const HD_HEIGHT: usize = 720;

/// R', G' and B' from 0 to 1. Below 0 and above 1 there is headroom.
type Rgb = [f32; 3];

const BLACK: Rgb = [0.0; 3];
const WHITE: Rgb = [1.0; 3];

/// White, yellow, cyan, green, magenta, red, blue, black.
const BARS: [Rgb; 8] = [
    WHITE,
    [1.0, 1.0, 0.0],
    [0.0, 1.0, 1.0],
    [0.0, 1.0, 0.0],
    [1.0, 0.0, 1.0],
    [1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0],
    BLACK,
];

/// Below the bars, by width: black, three stripes just around black to set
/// a screen's brightness (only the last may be seen), black, grey, white.
const BELOW_BARS: [f32; 8] = [0.0, -0.02, 0.0, 0.02, 0.0, 0.0, 0.5, 1.0];

const GRAY_STEPS: usize = 11;
/// Grid lines from top to bottom.
const GRID_ROWS: usize = 18;
/// Line widths of the four sharpness fields, in pixels.
const LINE_WIDTHS: [usize; 4] = [1, 2, 3, 4];

pub struct Picture {
    pub width: usize,
    pub height: usize,
    /// UYVY, without gaps between the rows.
    pub data: Vec<u8>,
}

/// Luma weights of red and blue.
struct Matrix {
    red: f32,
    blue: f32,
}

impl Matrix {
    fn of(height: usize) -> Self {
        let (red, blue) = if height < HD_HEIGHT {
            (0.299, 0.114)
        } else {
            (0.2126, 0.0722)
        };
        Self { red, blue }
    }

    /// Y, Cb and Cr before rounding, in the 8 bit range 16 to 235 (240).
    fn convert(&self, [r, g, b]: Rgb) -> [f32; 3] {
        let luma = self.red * r + (1.0 - self.red - self.blue) * g + self.blue * b;
        [
            16.0 + 219.0 * luma,
            128.0 + 224.0 * (b - luma) / (2.0 * (1.0 - self.blue)),
            128.0 + 224.0 * (r - luma) / (2.0 * (1.0 - self.red)),
        ]
    }
}

/// Draws the picture; `width` is even.
pub fn draw(pattern: Pattern, width: usize, height: usize) -> Picture {
    let matrix = Matrix::of(height);
    let scene = Scene { width, height };
    let mut data = Vec::with_capacity(width * height * 2);

    for y in 0..height {
        for x in (0..width).step_by(2) {
            let [y0, u0, v0] = matrix.convert(scene.pixel(pattern, x, y));
            let [y1, u1, v1] = matrix.convert(scene.pixel(pattern, x + 1, y));
            // Two pixels share one pair of chroma values.
            data.extend([(u0 + u1) / 2.0, y0, (v0 + v1) / 2.0, y1].map(code));
        }
    }

    Picture {
        width,
        height,
        data,
    }
}

/// 0 and 255 are reserved for sync.
fn code(value: f32) -> u8 {
    value.round().clamp(1.0, 254.0) as u8
}

struct Scene {
    width: usize,
    height: usize,
}

impl Scene {
    fn pixel(&self, pattern: Pattern, x: usize, y: usize) -> Rgb {
        match pattern {
            Pattern::Bars75 => self.bars(x, y, 0.75),
            Pattern::Bars100 => self.bars(x, y, 1.0),
            Pattern::Gray => self.gray(x, y),
            Pattern::Grid => self.grid(x, y, BLACK),
            Pattern::Circle => self.circle(x, y),
            Pattern::Sharpness => self.sharpness(x, y),
            Pattern::Motion => [0.25; 3],
            Pattern::Black => BLACK,
            Pattern::Color(rgb) => rgb.map(|part| f32::from(part) / 255.0),
        }
    }

    /// Which of `count` columns of equal width holds `x`.
    fn column(&self, x: usize, count: usize) -> usize {
        x * count / self.width
    }

    fn bars(&self, x: usize, y: usize, level: f32) -> Rgb {
        let column = self.column(x, BARS.len());
        if y < self.height * 3 / 4 {
            BARS[column].map(|part| part * level)
        } else {
            [BELOW_BARS[column]; 3]
        }
    }

    /// Steps of 10 % above, the same way without steps below.
    fn gray(&self, x: usize, y: usize) -> Rgb {
        let value = if y < self.height / 2 {
            self.column(x, GRAY_STEPS) as f32 / (GRAY_STEPS - 1) as f32
        } else {
            x as f32 / (self.width - 1) as f32
        };
        [value; 3]
    }

    /// Squares from the middle outwards, and a frame on the outermost
    /// pixels: a screen that cuts or scales the picture shows.
    fn grid(&self, x: usize, y: usize, ground: Rgb) -> Rgb {
        let cell = (self.height / GRID_ROWS).max(2);
        let line = |at: usize, size: usize| {
            let edge = at == 0 || at == size - 1;
            edge || at.abs_diff(size / 2).is_multiple_of(cell)
        };

        if line(x, self.width) || line(y, self.height) {
            WHITE
        } else {
            ground
        }
    }

    /// A circle over the grid: round only with square pixels.
    fn circle(&self, x: usize, y: usize) -> Rgb {
        let radius = self.height as f32 * 0.45;
        let stroke = (self.height as f32 / 270.0).max(1.0);
        let across = x as f32 + 0.5 - self.width as f32 / 2.0;
        let down = y as f32 + 0.5 - self.height as f32 / 2.0;

        if (across.hypot(down) - radius).abs() < stroke {
            [1.0, 1.0, 0.0]
        } else {
            self.grid(x, y, [0.25; 3])
        }
    }

    /// Lines of 1 to 4 pixels, upright above and level below. Scaled on the
    /// way, the finest turn grey or show waves.
    fn sharpness(&self, x: usize, y: usize) -> Rgb {
        let width = LINE_WIDTHS[self.column(x, LINE_WIDTHS.len())];
        let along = if y < self.height / 2 { x } else { y };
        if (along / width).is_multiple_of(2) {
            WHITE
        } else {
            BLACK
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    impl Picture {
        /// Y, Cb, Cr
        fn at(&self, x: usize, y: usize) -> [u8; 3] {
            let pair = (y * self.width + x / 2 * 2) * 2;
            let bytes = &self.data[pair..pair + 4];
            [bytes[1 + x % 2 * 2], bytes[0], bytes[2]]
        }
    }

    /// The code values ITU-R BT.709 gives 75 % and 100 % bars in 8 bit.
    #[test]
    fn bars_have_the_values_of_the_standard() {
        let bars = |pattern| {
            let picture = draw(pattern, 1920, 1080);
            [0, 1, 2, 3, 4, 5, 6, 7].map(|bar| picture.at(bar * 240 + 120, 100))
        };

        assert_eq!(
            bars(Pattern::Bars75),
            [
                [180, 128, 128],
                [168, 44, 136],
                [145, 147, 44],
                [133, 63, 52],
                [63, 193, 204],
                [51, 109, 212],
                [28, 212, 120],
                [16, 128, 128],
            ]
        );
        assert_eq!(bars(Pattern::Bars100)[1], [219, 16, 138]);
    }

    #[test]
    fn small_pictures_use_bt601() {
        let red = draw(Pattern::Color([255, 0, 0]), 720, 576);
        assert_eq!(red.at(10, 10), [81, 90, 240]);
    }

    #[test]
    fn below_the_bars_only_one_stripe_is_brighter_than_black() {
        let picture = draw(Pattern::Bars75, 1920, 1080);
        let luma = [0, 1, 2, 3, 4].map(|field| picture.at(field * 240 + 120, 1000)[0]);
        assert_eq!(luma, [16, 12, 16, 20, 16]);
    }

    #[test]
    fn the_grid_reaches_the_outermost_pixels() {
        let picture = draw(Pattern::Grid, 1280, 720);
        for (x, y) in [(0, 5), (1279, 5), (5, 0), (5, 719), (640, 7), (7, 360)] {
            assert_eq!(picture.at(x, y)[0], 235, "{x}, {y}");
        }
        assert_eq!(picture.at(5, 5)[0], 16);
    }

    #[test]
    fn gray_goes_from_black_to_white() {
        let picture = draw(Pattern::Gray, 1920, 1080);
        for y in [10, 1000] {
            assert_eq!(picture.at(0, y), [16, 128, 128]);
            assert_eq!(picture.at(1919, y), [235, 128, 128]);
        }
    }

    #[test]
    fn the_finest_lines_change_with_every_pixel() {
        let picture = draw(Pattern::Sharpness, 1920, 1080);
        assert_eq!(
            [0, 1, 2, 3].map(|x| picture.at(x, 0)[0]),
            [235, 16, 235, 16]
        );
        assert_eq!([540, 541].map(|y| picture.at(0, y)[0]), [235, 16]);
    }

    #[test]
    fn the_circle_is_round() {
        let picture = draw(Pattern::Circle, 1920, 1080);
        // 486 pixels from the middle in both directions: yellow.
        let yellow = |[_, cb, _]: [u8; 3]| cb < 60;
        assert!(yellow(picture.at(960 + 486, 545)));
        assert!(yellow(picture.at(965, 540 + 485)));
    }
}
