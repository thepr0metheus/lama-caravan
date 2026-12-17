//! Engine icon validation and its public projection. The browser receives only an emoji or an inert image URL.

use super::runner::PackageFacts;
use crate::store::base::Document;
use net::Base64Std;
use resvg::{tiny_skia, usvg};
use rules::{AppError, Coerce, engine_icon::EngineIconFile};
use serde_json::{Value, json};
use std::io::Cursor;

/// A validated icon in the form the controller keeps and serves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineIcon {
    /// One Unicode emoji, including its presentation or joiner sequence.
    Emoji(String),
    /// An inert PNG or WebP data URL.
    Image(String),
}

impl EngineIcon {
    const ENCODED: usize = EngineIconFile::BYTES.div_ceil(3) * 4;
    const MAX_SIDE: u32 = 2048;
    const SVG_SIDE: u32 = 120;

    fn refusal() -> AppError {
        AppError::new("use one emoji or a usable square PNG, WebP or SVG up to 64 KiB")
            .said("engineIconInvalid", std::iter::empty::<(&str, &str)>())
    }

    /// An override supplied by an admin. Null means return to the package's choice.
    pub fn asked(value: &Value) -> Result<Option<Self>, AppError> {
        match value {
            Value::Null => Ok(None),
            Value::String(text) => Self::emoji(text).map(Some).ok_or_else(Self::refusal),
            Value::Object(fields) if fields.len() == 1 => Self::file(value.get("data")).map(Some),
            _ => Err(Self::refusal()),
        }
    }

    /// A legacy or package emoji. Old packages with another string still load and have no mark.
    pub fn emoji(text: &str) -> Option<Self> {
        let text = text.trim();
        emojis::get(text).map(|_| Self::Emoji(text.to_string()))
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

    /// Decode an inspected package file or an uploaded icon.
    pub fn file(data: Option<&Value>) -> Result<Self, AppError> {
        let encoded = data.and_then(Value::as_str).filter(|text| text.len() <= Self::ENCODED).ok_or_else(Self::refusal)?;
        let bytes = Base64Std::decode(encoded).ok_or_else(Self::refusal)?;
        Self::image(&bytes)
    }

    /// Accept contents, regardless of the upload's file name or declared media type.
    pub fn image(bytes: &[u8]) -> Result<Self, AppError> {
        if bytes.is_empty() || bytes.len() > EngineIconFile::BYTES {
            return Err(Self::refusal());
        }
        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            Self::png(bytes).ok_or_else(Self::refusal)?;
            return Ok(Self::data_url("png", bytes));
        }
        if bytes.starts_with(b"RIFF") {
            Self::webp(bytes).ok_or_else(Self::refusal)?;
            return Ok(Self::data_url("webp", bytes));
        }
        let png = Self::svg(bytes).ok_or_else(Self::refusal)?;
        Ok(Self::data_url("png", &png))
    }

    fn square(width: u32, height: u32) -> bool {
        width == height && (1..=Self::MAX_SIDE).contains(&width)
    }

    fn png(bytes: &[u8]) -> Option<()> {
        let mut decoder = png::Decoder::new(Cursor::new(bytes));
        decoder.set_limits(png::Limits { bytes: 32 * 1024 * 1024 });
        let mut reader = decoder.read_info().ok()?;
        let info = reader.info();
        if !Self::square(info.width, info.height) || info.animation_control.is_some() {
            return None;
        }
        let mut pixels = vec![0; reader.output_buffer_size()?];
        reader.next_frame(&mut pixels).ok()?;
        reader.finish().ok()
    }

    fn webp(bytes: &[u8]) -> Option<()> {
        let mut reader = image_webp::WebPDecoder::new(Cursor::new(bytes)).ok()?;
        reader.set_memory_limit(32 * 1024 * 1024);
        let (width, height) = reader.dimensions();
        if !Self::square(width, height) || reader.is_animated() {
            return None;
        }
        reader.read_image(&mut vec![0; reader.output_buffer_size()?]).ok()
    }

    fn svg(bytes: &[u8]) -> Option<Vec<u8>> {
        // A vector picture may not read local or remote resources, including nested image data.
        let options = usvg::Options {
            image_href_resolver: usvg::ImageHrefResolver {
                resolve_data: Box::new(|_, _, _| None),
                resolve_string: Box::new(|_, _| None),
            },
            ..usvg::Options::default()
        };
        let xml = roxmltree::Document::parse_with_options(
            std::str::from_utf8(bytes).ok()?,
            roxmltree::ParsingOptions { nodes_limit: 1024, ..roxmltree::ParsingOptions::default() },
        )
        .ok()?;
        if xml.descendants().filter(|node| node.has_tag_name("use")).count() > 16 {
            return None;
        }
        let tree = usvg::Tree::from_xmltree(&xml, &options).ok()?;
        let size = tree.size();
        if size.width() != size.height() || size.width() <= 0.0 || !size.width().is_finite() {
            return None;
        }
        let mut pixmap = tiny_skia::Pixmap::new(Self::SVG_SIDE, Self::SVG_SIDE)?;
        let scale = Self::SVG_SIDE as f32 / size.width();
        resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
        if !pixmap.pixels().iter().any(|pixel| pixel.alpha() != 0) {
            return None;
        }
        pixmap.encode_png().ok()
    }

    fn data_url(kind: &str, bytes: &[u8]) -> Self {
        Self::Image(format!("data:image/{kind};base64,{}", Base64Std::encode(bytes)))
    }

    /// Read the normalized representation from the controller's document.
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

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test stops where an icon case fails")]

    use super::*;

    const SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><script>alert(1)</script><rect width="10" height="10" fill="#f00"/></svg>"##;

    #[test]
    fn accepts_real_png_webp_and_svg_contents() {
        let png = tiny_skia::Pixmap::new(2, 2).unwrap().encode_png().unwrap();
        let mut webp = Vec::new();
        image_webp::WebPEncoder::new(&mut webp).encode(&[255; 16], 2, 2, image_webp::ColorType::Rgba8).unwrap();
        assert!(matches!(EngineIcon::image(&png).unwrap(), EngineIcon::Image(url) if url.starts_with("data:image/png;base64,")));
        assert!(
            matches!(EngineIcon::image(&webp).unwrap(), EngineIcon::Image(url) if url.starts_with("data:image/webp;base64,"))
        );

        let rendered = EngineIcon::image(SVG).unwrap();
        let EngineIcon::Image(url) = rendered else { unreachable!() };
        let encoded = url.strip_prefix("data:image/png;base64,").unwrap();
        let bytes = Base64Std::decode(encoded).unwrap();
        EngineIcon::png(&bytes).unwrap();
        assert!(!bytes.windows(6).any(|window| window == b"script"), "only pixels leave the controller");
        assert!(EngineIcon::stored(&json!({"image": url})).is_some());
    }

    #[test]
    fn refuses_empty_corrupt_large_and_non_square_images() {
        let wide = tiny_skia::Pixmap::new(2, 1).unwrap().encode_png().unwrap();
        let valid = tiny_skia::Pixmap::new(2, 2).unwrap().encode_png().unwrap();
        let truncated = valid.get(..valid.len() - 12).unwrap();
        let script_only = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><script>alert(1)</script></svg>"#;
        let rectangle = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 10"><rect width="20" height="10"/></svg>"#;
        let dtd = br#"<!DOCTYPE svg [<!ENTITY label "3">]><svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="&label;" height="10"/></svg>"#;
        for bad in [b"".as_slice(), b"RIFF nonsense", b"<html></html>", &wide, truncated, rectangle, script_only, dtd] {
            assert!(EngineIcon::image(bad).is_err(), "{bad:?}");
        }
        let mut webp = Vec::new();
        image_webp::WebPEncoder::new(&mut webp).encode(&[255; 8], 2, 1, image_webp::ColorType::Rgba8).unwrap();
        assert!(EngineIcon::image(&webp).is_err());
        assert!(EngineIcon::image(&vec![0; EngineIconFile::BYTES + 1]).is_err());
        assert!(EngineIcon::asked(&json!({"data":"!!!!"})).is_err());
        assert!(EngineIcon::asked(&json!("word")).is_err());
        assert!(EngineIcon::asked(&json!("🙂🙂")).is_err());
        assert_eq!(EngineIcon::asked(&json!("👩🏽‍💻")).unwrap(), Some(EngineIcon::Emoji("👩🏽‍💻".into())));
    }
}
