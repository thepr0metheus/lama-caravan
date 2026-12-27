//! The rule of an engine icon: what the controller keeps as an engine's mark and how it serves it. A picture arrives as bytes the
//! operator uploaded or as bytes fetched by an address he wrote (#723); it leaves as one PNG — the central square of the picture,
//! at most `EngineIcon::SIDE` on a side. The address and its fetching stand in `download.rs`, the square and the shrinking in
//! `prep.rs`, and what the body of a request asked in `asked.rs`.

mod asked;
mod download;
mod prep;
#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests;

use super::runner::PackageFacts;
use crate::store::base::Document;
use net::Base64Std;
use prep::{Depth, Pixels};
use resvg::{tiny_skia, usvg};
use rules::{AppError, Coerce, engine_icon::EngineIconFile};
use serde_json::{Value, json};
use std::io::Cursor;

pub use asked::{ByAddress, IconGiven};

/// A validated icon in the form the controller keeps and serves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineIcon {
    /// One Unicode emoji, including its presentation or joiner sequence.
    Emoji(String),
    /// An inert PNG data URL, the picture cut to its central square and shrunk to `SIDE` at most.
    Image(String),
}

impl EngineIcon {
    const ENCODED: usize = EngineIconFile::BYTES.div_ceil(3) * 4;
    /// The longest side a decoder is let to read: held before a pixel is allocated, so a big number in a header never buys memory.
    const MAX_SIDE: u32 = 2048;
    const SVG_SIDE: u32 = 120;
    /// The side an icon is kept at (#723): a bigger picture is shrunk to it, a smaller one is left its own size, for a list of
    /// engines filled with blurry enlargements is worse than a list of marks of two sizes.
    const SIDE: usize = 128;
    /// What one decoder may use of memory at most, unchanged since before #723: the side is held under this.
    const DECODER_BYTES: usize = 32 * 1024 * 1024;

    /// A picture the caravan cannot use. The formats are named in words because a person who sent a JPEG has to learn why it is not
    /// taken; «square» is gone from them, since a picture that is not square is cut now, not refused (#723).
    fn refusal() -> AppError {
        AppError::new("use one emoji or a PNG, WebP or SVG picture").said("engineIconInvalid", std::iter::empty::<(&str, &str)>())
    }

    /// A picture of more than one frame: a mark that moves on the board is not what was asked for.
    fn animated() -> AppError {
        AppError::new("the icon is an animated picture").said("engineIconAnimated", std::iter::empty::<(&str, &str)>())
    }

    /// The picture is cut, shrunk, and still does not fit: there is nothing left for the operator to make smaller, so the refusal
    /// says the size and does not ask him to shrink anything (#723).
    fn kept_too_big() -> AppError {
        let kib = EngineIconFile::BYTES / 1024;
        AppError::new(format!("the icon is bigger than {kib} KiB even after the caravan shrank it"))
            .said("engineIconStoredBig", [("kib", kib.to_string())])
    }

    /// An address the caravan will not knock on: none was written, one that is not http or https, or one that does not read. The
    /// same words for a body that chose the way «by address» and left the field empty (#723).
    fn web_address() -> AppError {
        AppError::new("the icon's address is http:// or https://").said("engineIconUrlHttp", std::iter::empty::<(&str, &str)>())
    }

    /// A picture by address belongs to the engine's editor: the same form of value two writings read, and the owner said — only
    /// there (#723). The rule is the controller's, not only the page's: a request that says an address to the adding is refused.
    fn address_not_here() -> AppError {
        AppError::new("an icon by address is set in the engine's editor")
            .said("engineIconUrlAdded", std::iter::empty::<(&str, &str)>())
    }

    /// The one emoji `text` is, in the form that asks for its picture: a keyboard may type the gear without that sign, and it is the same gear. None for words and for two of them.
    pub fn one(text: &str) -> Option<&'static str> {
        emojis::get(text.trim()).map(emojis::Emoji::as_str)
    }

    /// A legacy or package emoji. Old packages with another string still load and have no mark.
    pub fn emoji(text: &str) -> Option<Self> {
        Self::one(text).map(|_| Self::Emoji(text.trim().to_string()))
    }

    /// A linked package may name the file included in the scout's look at its pinned tag.
    pub fn linked(facts: &PackageFacts, file: Option<&Value>) -> Result<Option<Self>, AppError> {
        let Some(name) = facts.icon.as_deref() else { return Ok(None) };
        if EngineIconFile::accepts(name) {
            let file = file.filter(|file| file.get("name").and_then(Value::as_str) == Some(name)).ok_or_else(Self::refusal)?;
            return Self::file(file.get("data")).map(Some);
        }
        Self::emoji(name).map(Some).ok_or_else(Self::refusal)
    }

    /// The compiled-in image or emoji of a catalog package.
    pub fn package(facts: &PackageFacts) -> Option<Self> {
        facts.icon_image.clone().or_else(|| facts.icon.as_deref().and_then(Self::emoji))
    }

    /// An inspected package file or a picture the operator picked: the ceiling of this door is the one it had before #723, the
    /// shared 64 KiB of what the caravan keeps. The address door holds its own, bigger one in `download.rs` — a picture fetched from
    /// somewhere else has to be big before the caravan makes it small — and what the two doors share is what comes after:
    /// preparation, one for both of them.
    pub fn file(data: Option<&Value>) -> Result<Self, AppError> {
        let encoded = data.and_then(Value::as_str).filter(|text| text.len() <= Self::ENCODED).ok_or_else(Self::refusal)?;
        let bytes = Base64Std::decode(encoded).ok_or_else(Self::refusal)?;
        if bytes.len() > EngineIconFile::BYTES {
            return Err(Self::refusal());
        }
        Self::image(&bytes)
    }

    /// Accept contents, regardless of the upload's file name or declared media type. What comes out is always a PNG made to size:
    /// a WebP kept as a WebP before #723 comes back as a PNG, and a picture that is not square is cut to its central square.
    pub fn image(bytes: &[u8]) -> Result<Self, AppError> {
        let png = Self::picture(bytes)?;
        if png.len() > EngineIconFile::BYTES {
            return Err(Self::kept_too_big());
        }
        Ok(Self::data_url("png", &png))
    }

    /// The bytes by what they are and not by what is said about them: PNG and WebP are decoded, SVG is drawn. Both ways end the
    /// same — pixels, their central square, at most `SIDE` of them — which is why one rule holds every icon the caravan keeps.
    /// The ceiling of the input is not held here: each of the two doors holds its own, 64 KiB of a file and 2 MiB of an address.
    fn picture(bytes: &[u8]) -> Result<Vec<u8>, AppError> {
        if bytes.is_empty() {
            return Err(Self::refusal());
        }
        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Self::png(bytes);
        }
        if bytes.starts_with(b"RIFF") {
            return Self::webp(bytes);
        }
        Self::svg(bytes)
    }

    /// The sides a decoder is let to read, asked of the header before a pixel is allocated. Equality of the sides is not asked:
    /// what stands outside the central square is cut off (#723).
    fn sides(width: u32, height: u32) -> Result<(), AppError> {
        if (1..=Self::MAX_SIDE).contains(&width) && (1..=Self::MAX_SIDE).contains(&height) {
            return Ok(());
        }
        Err(Self::refusal())
    }

    /// A PNG's pixels, made to size. The decoder is asked for 8-bit pixels on purpose: an index, a grey or a 16-bit picture
    /// comes otherwise in a shape the pixels of an icon are not made of.
    fn png(bytes: &[u8]) -> Result<Vec<u8>, AppError> {
        let mut decoder = png::Decoder::new(Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        decoder.set_limits(png::Limits { bytes: Self::DECODER_BYTES });
        let mut reader = decoder.read_info().map_err(|_| Self::refusal())?;
        let (width, height, moving) = {
            let info = reader.info();
            (info.width, info.height, info.animation_control.is_some())
        };
        Self::sides(width, height)?;
        if moving {
            return Err(Self::animated());
        }
        let mut pixels = vec![0; reader.output_buffer_size().ok_or_else(Self::refusal)?];
        let said = reader.next_frame(&mut pixels).map_err(|_| Self::refusal())?;
        reader.finish().map_err(|_| Self::refusal())?;
        Pixels::of(pixels, width as usize, height as usize, Depth::of_png(said.color_type)?)?.kept()
    }

    /// A WebP's pixels, made to size. Where the picture has no alpha the decoder gives three channels, and the fourth is written
    /// opaque.
    fn webp(bytes: &[u8]) -> Result<Vec<u8>, AppError> {
        let mut reader = image_webp::WebPDecoder::new(Cursor::new(bytes)).map_err(|_| Self::refusal())?;
        reader.set_memory_limit(Self::DECODER_BYTES);
        let (width, height) = reader.dimensions();
        Self::sides(width, height)?;
        if reader.is_animated() {
            return Err(Self::animated());
        }
        let depth = if reader.has_alpha() { Depth::Rgba } else { Depth::Rgb };
        let mut pixels = vec![0; reader.output_buffer_size().ok_or_else(Self::refusal)?];
        reader.read_image(&mut pixels).map_err(|_| Self::refusal())?;
        Pixels::of(pixels, width as usize, height as usize, depth)?.kept()
    }

    /// An SVG drawn as it was drawn before, at `SVG_SIDE` — which is under `SIDE`, so there is nothing to shrink and its PNG is
    /// kept as drawn; aligning 120 with 128 is the small task #723 leaves over. A drawing that is not square is cut to its central
    /// square, as a picture is, and not refused. A vector picture may not read local or remote resources, including nested image
    /// data.
    fn svg(bytes: &[u8]) -> Result<Vec<u8>, AppError> {
        let options = usvg::Options {
            image_href_resolver: usvg::ImageHrefResolver {
                resolve_data: Box::new(|_, _, _| None),
                resolve_string: Box::new(|_, _| None),
            },
            ..usvg::Options::default()
        };
        let text = std::str::from_utf8(bytes).map_err(|_| Self::refusal())?;
        let xml = roxmltree::Document::parse_with_options(
            text,
            roxmltree::ParsingOptions { nodes_limit: 1024, ..roxmltree::ParsingOptions::default() },
        )
        .map_err(|_| Self::refusal())?;
        if xml.descendants().filter(|node| node.has_tag_name("use")).count() > 16 {
            return Err(Self::refusal());
        }
        let tree = usvg::Tree::from_xmltree(&xml, &options).map_err(|_| Self::refusal())?;
        let size = tree.size();
        let (wide, high) = (size.width(), size.height());
        if wide <= 0.0 || high <= 0.0 || !wide.is_finite() || !high.is_finite() {
            return Err(Self::refusal());
        }
        let side = wide.min(high);
        let scale = Self::SVG_SIDE as f32 / side;
        // The central square of the drawing, moved to the raster's own square: what stands outside is never drawn.
        let draw =
            tiny_skia::Transform::from_row(scale, 0.0, 0.0, scale, scale * (side - wide) / 2.0, scale * (side - high) / 2.0);
        let mut pixmap = tiny_skia::Pixmap::new(Self::SVG_SIDE, Self::SVG_SIDE).ok_or_else(Self::refusal)?;
        resvg::render(&tree, draw, &mut pixmap.as_mut());
        if !pixmap.pixels().iter().any(|pixel| pixel.alpha() != 0) {
            return Err(Self::refusal());
        }
        pixmap.encode_png().map_err(|_| Self::refusal())
    }

    fn data_url(kind: &str, bytes: &[u8]) -> Self {
        Self::Image(format!("data:image/{kind};base64,{}", Base64Std::encode(bytes)))
    }

    /// Read the normalized representation from the controller's document. A `data:image/webp` address stays readable: what was
    /// kept before #723 is kept, and a new WebP is stored as a PNG.
    pub fn stored(value: &Value) -> Option<Self> {
        if let Some(text) = value.as_str() {
            return Self::emoji(text);
        }
        let url = value.get("image")?.as_str()?;
        let (_, data) = url.split_once(',')?;
        if !(url.starts_with("data:image/png;base64,") || url.starts_with("data:image/webp;base64,"))
            || data.is_empty()
            || data.len() > Self::ENCODED
            || !data.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"+/=".contains(&byte))
        {
            return None;
        }
        Some(Self::Image(url.to_string()))
    }

    /// The stored representation. No source SVG is kept.
    pub fn value(&self) -> Value {
        match self {
            Self::Emoji(text) => json!(text),
            Self::Image(url) => json!({"image": url}),
        }
    }

    /// Project one resolved choice on any engine row. Keep the legacy string field for cached clients.
    pub fn say(row: &mut Value, icon: Option<&Self>) {
        let emoji = match icon {
            Some(Self::Emoji(text)) => text.as_str(),
            _ => "",
        };
        Coerce::put(row, "icon", json!(emoji));
        if let Some(Self::Image(url)) = icon {
            Coerce::put(row, "iconImage", json!(url));
        }
    }
}

/// Controller-owned overrides live separately from package versions and installation state.
pub struct EngineIcons;

impl EngineIcons {
    const KEY: &'static str = "engineIcons";

    /// A linked package image as normalized when its pinned description was added.
    pub fn linked_image(entry: &Value) -> Option<EngineIcon> {
        entry.get("packageIcon").and_then(EngineIcon::stored)
    }

    /// A saved choice, when the operator made one.
    pub fn get(doc: &Document, id: &str) -> Option<EngineIcon> {
        doc.get(Self::KEY)?.get(id).and_then(EngineIcon::stored)
    }

    /// Replace or clear a choice in the same document write as its engine.
    pub fn put(doc: &mut Document, id: &str, icon: Option<EngineIcon>) {
        let mut icons = match doc.shift_remove(Self::KEY) {
            Some(Value::Object(icons)) => icons,
            _ => serde_json::Map::new(),
        };
        if let Some(icon) = icon {
            icons.insert(id.into(), icon.value());
        } else {
            icons.shift_remove(id);
        }
        if !icons.is_empty() {
            doc.insert(Self::KEY.into(), Value::Object(icons));
        }
    }

    /// The resolved choice on a row. The closure keeps package decoding out of the override path.
    pub fn say(doc: &Document, id: &str, row: &mut Value, package: impl FnOnce() -> Option<EngineIcon>) {
        let icon = Self::get(doc, id);
        if icon.is_some() {
            Coerce::put(row, "iconOverride", json!(true));
        }
        EngineIcon::say(row, icon.or_else(package).as_ref());
    }
}
