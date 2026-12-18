//! Making a picture the size an engine icon is kept at (#723): the central square of it, then the average of blocks of pixels, and
//! never a picture drawn bigger. Every icon the controller keeps goes this one way — a file the operator uploaded, a picture fetched
//! by an address he wrote, a package's own picture — so that the rule is one and lives in one place.

use super::EngineIcon;
use resvg::tiny_skia;
use rules::AppError;

/// How many bytes one pixel of a decoded picture has, as the decoder that read it gives them.
#[derive(Clone, Copy)]
pub(crate) enum Depth {
    /// One grey channel.
    Grey,
    /// One grey channel and its alpha.
    GreyAlpha,
    /// Three colour channels: the picture says nothing of alpha, so it is opaque.
    Rgb,
    /// Three colour channels and their alpha.
    Rgba,
}

impl Depth {
    /// What the PNG decoder gives once 8-bit pixels have been asked for. A palette is gone by then, `EXPAND` having turned it into
    /// colours; an index that still comes is a picture whose pixels we cannot make.
    pub(crate) fn of_png(color: png::ColorType) -> Result<Self, AppError> {
        match color {
            png::ColorType::Grayscale => Ok(Self::Grey),
            png::ColorType::GrayscaleAlpha => Ok(Self::GreyAlpha),
            png::ColorType::Rgb => Ok(Self::Rgb),
            png::ColorType::Rgba => Ok(Self::Rgba),
            png::ColorType::Indexed => Err(EngineIcon::refusal()),
        }
    }

    /// The channels of one pixel.
    fn channels(self) -> usize {
        match self {
            Self::Grey => 1,
            Self::GreyAlpha => 2,
            Self::Rgb => 3,
            Self::Rgba => 4,
        }
    }
}

/// One decoded picture: its pixels as PNG and WebP store them — a colour with its alpha beside it, not multiplied by it — four
/// bytes to a pixel, with the size its header promised.
pub(crate) struct Pixels {
    bytes: Vec<u8>,
    width: usize,
    height: usize,
}

impl Pixels {
    const RGBA: usize = 4;

    /// The decoder's pixels as four bytes a pixel: one to three channels become RGBA, and a picture that says nothing of alpha is
    /// opaque. Pixels that do not fill the size the header promised are a picture no icon is made of.
    pub(crate) fn of(bytes: Vec<u8>, width: usize, height: usize, depth: Depth) -> Result<Self, AppError> {
        if bytes.len() != width * height * depth.channels() {
            return Err(EngineIcon::refusal());
        }
        let mut rgba = Vec::new();
        match depth {
            // Four channels already: the buffer the decoder wrote into is the pixels, and nothing is copied again.
            Depth::Rgba => rgba = bytes,
            Depth::Grey => {
                rgba.reserve(bytes.len() * Self::RGBA);
                for grey in &bytes {
                    rgba.extend([*grey, *grey, *grey, 255]);
                }
            }
            Depth::GreyAlpha => {
                rgba.reserve(bytes.len() * 2);
                let mut rest = bytes.as_slice();
                while let Some(([grey, alpha], next)) = rest.split_first_chunk::<2>() {
                    rgba.extend([*grey, *grey, *grey, *alpha]);
                    rest = next;
                }
            }
            Depth::Rgb => {
                rgba.reserve(bytes.len() + bytes.len() / 3);
                for pixel in bytes.as_chunks::<3>().0 {
                    rgba.extend_from_slice(pixel);
                    rgba.push(255);
                }
            }
        }
        Ok(Self { bytes: rgba, width, height })
    }

    /// The picture as the controller keeps it: its central square, the blocks of its pixels averaged, `EngineIcon::SIDE` on a side
    /// at most, written out as PNG. A picture smaller than that stays its own size — enlarging a small mark is what fills a list of
    /// engines with blur.
    pub(crate) fn kept(self) -> Result<Vec<u8>, AppError> {
        let side = self.width.min(self.height);
        let out = side.min(EngineIcon::SIDE);
        let (left, top) = ((self.width - side) / 2, (self.height - side) / 2);
        let mut pixels = Vec::with_capacity(out * out * Self::RGBA);
        for row in 0..out {
            for column in 0..out {
                let (red, green, blue, alpha) = self.block(
                    left + column * side / out,
                    left + (column + 1) * side / out,
                    top + row * side / out,
                    top + (row + 1) * side / out,
                )?;
                // A colour weighed by its alpha is never more than that alpha, so none of the four averages passes 255.
                pixels.extend([red as u8, green as u8, blue as u8, alpha as u8]);
            }
        }
        let size = tiny_skia::IntSize::from_wh(out as u32, out as u32).ok_or_else(EngineIcon::refusal)?;
        let pixmap = tiny_skia::Pixmap::from_vec(pixels, size).ok_or_else(EngineIcon::refusal)?;
        pixmap.encode_png().map_err(|_| EngineIcon::refusal())
    }

    /// The average of one block of pixels as the container of pixels wants it: every colour weighed by its own alpha, so a
    /// transparent edge adds nothing to its neighbours and leaves no dark fringe behind. What comes out is multiplied by its alpha
    /// already, which is what the container takes and what the PNG writer turns back.
    fn block(&self, x0: usize, x1: usize, y0: usize, y1: usize) -> Result<(u64, u64, u64, u64), AppError> {
        let (mut red, mut green, mut blue, mut alpha) = (0u64, 0u64, 0u64, 0u64);
        for y in y0..y1 {
            let row = self.row(y)?;
            let band = row.get(x0 * Self::RGBA..x1 * Self::RGBA).ok_or_else(EngineIcon::refusal)?;
            for pixel in band.chunks(Self::RGBA) {
                let [red_, green_, blue_, weight] = <[u8; 4]>::try_from(pixel).map_err(|_| EngineIcon::refusal())?;
                red += Self::weighed(red_, weight as u64);
                green += Self::weighed(green_, weight as u64);
                blue += Self::weighed(blue_, weight as u64);
                alpha += weight as u64;
            }
        }
        let most = ((x1 - x0) * (y1 - y0)) as u64;
        Ok((red / most, green / most, blue / most, alpha / most))
    }

    /// One row of the picture.
    fn row(&self, y: usize) -> Result<&[u8], AppError> {
        self.bytes.get(y * self.width * Self::RGBA..(y + 1) * self.width * Self::RGBA).ok_or_else(EngineIcon::refusal)
    }

    /// A colour multiplied by its alpha, the way the rasterizer multiplies it: `(c·a + 128 + ((c·a + 128) >> 8)) >> 8`.
    fn weighed(colour: u8, alpha: u64) -> u64 {
        let times = colour as u64 * alpha;
        (times + 128 + ((times + 128) >> 8)) >> 8
    }
}
