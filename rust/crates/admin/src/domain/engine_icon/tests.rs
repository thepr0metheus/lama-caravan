//! The rule of an engine icon: what a body may ask it to become and what is refused, how a picture is cut to its central square and
//! made smaller (#723), and what does not answer a fetch by address. The fetch is proved against a stand-in server the test itself
//! starts on the loopback address: the tests of the caravan never go out to the network.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic, reason = "a test may stop where it found something wrong")]

use super::download::{Address, EngineIconDownload};
use super::*;
use crate::tests::HandClock;
use plumbing::HttpClient;
use serde_json::json;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::mpsc::{Receiver, channel};

const SQUARE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><script>alert(1)</script><rect width="10" height="10" fill="#f00"/></svg>"##;
const WIDE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 10"><rect width="10" height="10" fill="#f00"/><rect x="10" width="10" height="10" fill="#00f"/></svg>"##;

/// A square of `side` white pixels as an operator uploads it: PNG of RGBA pixels.
fn picture(side: u32) -> Vec<u8> {
    png_of(&vec![255; (side * side * 4) as usize], side, side)
}

/// Pixels a PNG cannot fold up: a big picture of the kind somebody points an address at, before the caravan makes it small.
fn scattered(side: u32) -> Vec<u8> {
    let mut pixels = Vec::new();
    let mut state = 0x2545_F491_4F6C_DD1Du64;
    for _ in 0..side * side {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        pixels.extend([state as u8, (state >> 8) as u8, (state >> 16) as u8, 255]);
    }
    pixels
}

/// PNG of `width` by `height` pixels given as RGBA: straight colours, as PNG stores them, not multiplied by their alpha.
fn png_of(pixels: &[u8], width: u32, height: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let mut writer = png::Encoder::new(&mut out, width, height);
    writer.set_color(png::ColorType::Rgba);
    writer.set_depth(png::BitDepth::Eight);
    writer.write_header().unwrap().write_image_data(pixels).unwrap();
    out
}

/// Every colour at once, so that nothing of the picture compresses away.
fn noise(side: u32) -> Vec<u8> {
    let mut pixels = Vec::new();
    for pixel in 0..side * side {
        let (red, green, blue) = ((pixel % 251) as u8, (pixel % 199) as u8, (pixel % 149) as u8);
        pixels.extend([red, green, blue, (pixel % 256) as u8]);
    }
    pixels
}

/// The bytes of an icon the controller kept, and its size: the picture is a PNG, whatever it arrived as.
fn kept(icon: &EngineIcon) -> (Vec<u8>, Vec<u8>, u32, u32) {
    let EngineIcon::Image(url) = icon else { panic!("an image icon was asked for") };
    assert!(url.starts_with("data:image/png;base64,"), "{url}");
    let bytes = Base64Std::decode(url.split_once(',').unwrap().1).unwrap();
    let mut reader = png::Decoder::new(Cursor::new(&bytes)).read_info().unwrap();
    let (width, height) = reader.info().size();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    reader.next_frame(&mut pixels).unwrap();
    (bytes, pixels, width, height)
}

/// The red of the pixel at `column`, `row` of kept pixels.
fn red(pixels: &[u8], width: u32, column: u32, row: u32) -> u8 {
    pixels[((row * width + column) as usize) * 4]
}

/// The alpha of the same pixel.
fn alpha(pixels: &[u8], width: u32, column: u32, row: u32) -> u8 {
    pixels[((row * width + column) as usize) * 4 + 3]
}

/// A stand-in server of one answer per path, on the loopback only: its status line, its fields, its body. Each request it took comes
/// out of the receiver, as its whole head.
fn stand_in(table: Vec<(&'static str, &'static str, &'static str, Vec<u8>)>) -> (String, Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    let (told, asked) = channel();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut stream = stream;
            let mut head = vec![0u8; 8192];
            let read = stream.read(&mut head).unwrap();
            let asked_line = String::from_utf8_lossy(head.get(..read).unwrap()).into_owned();
            let path = asked_line.split_whitespace().nth(1).unwrap_or("").to_string();
            told.send(path.clone()).unwrap();
            let (status, fields, body) = table
                .iter()
                .find(|row| row.0 == path)
                .map_or(("404 Not Found", "", b"nothing here".to_vec()), |row| (row.1, row.2, row.3.clone()));
            let answer = format!("HTTP/1.1 {status}\r\n{fields}Content-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            stream.write_all(answer.as_bytes()).unwrap();
            stream.write_all(&body).unwrap();
        }
    });
    (address, asked)
}

/// The key a refusal says its words by, empty where it has no words of its own.
fn key(error: AppError) -> String {
    error.said.map(|said| said.key.to_string()).unwrap_or_default()
}

/// The clock of a fetch that need not wait for anything.
fn clock() -> (HttpClient, std::sync::Arc<HandClock>) {
    (HttpClient::new(), HandClock::at(0))
}

#[test]
fn every_format_the_caravan_takes_leaves_as_one_png() {
    let mut webp = Vec::new();
    image_webp::WebPEncoder::new(&mut webp).encode(&[255; 16], 2, 2, image_webp::ColorType::Rgba8).unwrap();
    for bytes in [&picture(2), &webp] {
        let (_, _, width, height) = kept(&EngineIcon::image(bytes).unwrap());
        assert_eq!((width, height), (2, 2), "a WebP leaves as a PNG of the same size, as every picture does (#723)");
    }
    let (png, _, size, _) = kept(&EngineIcon::image(SQUARE).unwrap());
    assert_eq!((size, size), (120, 120), "a drawing is drawn as it was drawn, under the side a picture is kept at");
    assert!(!png.windows(6).any(|window| window == b"script"), "the script of the drawing is not in what is kept");
    // What the controller kept before #723 is kept still: a WebP data address reads back, though a new WebP is stored as a PNG.
    let as_webp = json!({"image": format!("data:image/webp;base64,{}", Base64Std::encode(&webp))});
    assert!(matches!(EngineIcon::stored(&as_webp), Some(EngineIcon::Image(_))));
    assert!(EngineIcon::stored(&json!({"image": "data:image/png;base64,"})).is_none(), "an empty picture is none");
}

#[test]
fn a_drawing_that_is_not_square_is_cut_to_its_central_square_too() {
    // #723 closed the branch that refused a drawing of unequal sides. The drawing is two squares of a side each: red on the left,
    // blue on the right. Only the middle two thirds of it stand inside the central square, so the icon is red on its left half.
    let (_, pixels, width, height) = kept(&EngineIcon::image(WIDE).unwrap());
    assert_eq!((width, height), (120, 120), "the square the drawing is drawn into");
    let middle = height / 2;
    assert_eq!(red(&pixels, width, 10, middle), 255, "the red square is in the middle of the drawing");
    assert_eq!(red(&pixels, width, width - 11, middle), 0, "and the blue one is gone with the side that was cut off");
}

#[test]
fn a_picture_that_is_not_a_picture_is_refused_naming_the_formats_it_takes() {
    let valid = picture(2);
    let truncated = valid.get(..valid.len() - 12).unwrap();
    let script_only = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><script>alert(1)</script></svg>"#;
    let dtd = br#"<!DOCTYPE svg [<!ENTITY label "3">]><svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="&label;" height="10"/></svg>"#;
    let bad: Vec<&[u8]> = vec![&[][..], b"RIFF nonsense", b"<html></html>", truncated, script_only, dtd];
    for bytes in bad {
        assert_eq!(key(EngineIcon::image(bytes).unwrap_err()), "engineIconInvalid", "{bytes:?}");
    }
    let words = EngineIcon::image(b"JPEG bytes").unwrap_err().message;
    for kind in ["PNG", "WebP", "SVG"] {
        assert!(words.contains(kind), "the words name {kind}: {words}");
    }
    assert!(!words.contains("square"), "a picture that is not square is cut now, not refused: {words}");
}

/// The two doors of a picture hold two inputs (#723, the coordinator's word of 18.12): the file the operator picks keeps the 64 KiB
/// it always had — he sees the size of his own file — and 2 MiB belongs to a picture the caravan fetches, which has to be big
/// before the caravan makes it small. The same bytes answer differently at the two doors.
#[test]
fn a_picture_over_64_kib_is_refused_as_a_file_and_taken_by_address() {
    let bytes = png_of(&scattered(512), 512, 512);
    assert!(bytes.len() > EngineIconFile::BYTES, "the picture is over the ceiling of a file: {} bytes", bytes.len());
    let encoded = Base64Std::encode(&bytes);
    assert_eq!(key(EngineIcon::file(Some(&json!(encoded))).unwrap_err()), "engineIconInvalid");
    EngineIcon::image(&bytes).expect("the same bytes by address are taken and made to size");
}

#[test]
fn a_picture_that_is_not_square_is_cut_to_its_central_square() {
    // Two black columns, four white ones, two black ones again: the square of the smaller side is the white middle, and what stands
    // outside it is cut off rather than refused (#723).
    let mut pixels = Vec::new();
    for _ in 0..4 {
        for column in 0..8 {
            let shade = if (2..6).contains(&column) { 255 } else { 0 };
            pixels.extend([shade, shade, shade, 255]);
        }
    }
    let (_, kept, width, height) = kept(&EngineIcon::image(&png_of(&pixels, 8, 4)).unwrap());
    assert_eq!((width, height), (4, 4), "the square of the smaller side");
    assert!((0..4).all(|row| (0..4).all(|column| red(&kept, width, column, row) == 255)), "the middle, not the edge");
}

#[test]
fn a_bigger_picture_is_made_smaller_and_a_smaller_one_is_left_its_own_size() {
    // Two black rows across the top of a white square: after the shrinking the first row of the icon is dark and the middle is not.
    let mut pixels = Vec::new();
    for row in 0..256u32 {
        for _ in 0..256 {
            let shade = if row >= 2 { 255 } else { 0 };
            pixels.extend([shade, shade, shade, 255]);
        }
    }
    let (_, shrunk, width, height) = kept(&EngineIcon::image(&png_of(&pixels, 256, 256)).unwrap());
    assert_eq!((width, height), (128, 128), "the side an icon is kept at");
    assert_eq!(red(&shrunk, width, 0, 0), 0, "the dark rows are still dark");
    assert_eq!(red(&shrunk, width, 64, 64), 255, "and the light part is still light");

    let (_, shrunk, width, height) = kept(&EngineIcon::image(&picture(64)).unwrap());
    assert_eq!((width, height), (64, 64), "nothing is drawn bigger than it is");
    assert_eq!(red(&shrunk, width, 0, 0), 255);
}

#[test]
fn a_semi_transparent_edge_does_not_leave_a_dark_fringe() {
    // White up to column 126, nothing beyond it: the block of output that straddles the edge holds one white opaque pixel and one
    // that is wholly transparent. Averaged as plain colours it comes out grey; weighed by alpha the white stays white (#723).
    let mut pixels = Vec::new();
    for _ in 0..256u32 {
        for column in 0..256u32 {
            let white = column < 127;
            let shade = u8::from(white) * 255;
            pixels.extend([shade, shade, shade, shade]);
        }
    }
    let (_, kept, width, _) = kept(&EngineIcon::image(&png_of(&pixels, 256, 256)).unwrap());
    let (colour, weight) = (red(&kept, width, 63, 63), alpha(&kept, width, 63, 63));
    assert!((120..=135).contains(&weight), "half of the block is transparent: {weight}");
    assert!(colour > 250, "and the colour of the white half stays white: {colour}");
    assert_eq!(red(&kept, width, 64, 64), 0, "a wholly transparent block stays empty, not grey");
}

#[test]
fn a_picture_that_stays_too_big_after_the_shrinking_says_so_itself() {
    match EngineIcon::image(&png_of(&noise(1024), 1024, 1024)) {
        // Either what is kept fits the ceiling of storage...
        Ok(icon) => assert!(kept(&icon).0.len() <= EngineIconFile::BYTES),
        // ...or the refusal says that the caravan cannot make it smaller on its own.
        Err(error) => assert_eq!(key(error), "engineIconStoredBig", "not that the picture is corrupt"),
    }
}

#[test]
fn the_forms_of_an_icon_field_are_read_one_by_one() {
    let (http, clock) = clock();
    let read = |body: &Value| IconGiven::of(body, &http, clock.as_ref(), ByAddress::Editor);
    assert!(matches!(read(&json!({})).unwrap(), IconGiven::Kept), "no word about the icon: what is kept stays kept");
    assert!(matches!(read(&json!({"icon": null})).unwrap(), IconGiven::Cleared));
    assert!(matches!(read(&json!({"icon": "👩🏽‍💻"})).unwrap(), IconGiven::Chosen(EngineIcon::Emoji(_))));
    for body in &[
        json!({"icon": "word"}),
        json!({"icon": "🙂🙂"}),
        json!({"icon": {"data": "!!!!"}}),
        json!({"icon": {"data": "a4", "url": "https://example.org/logo.png"}}),
        json!({"icon": {"kind": "png"}}),
        json!({"icon": []}),
        json!({"icon": 3}),
    ] {
        assert_eq!(key(read(body).unwrap_err()), "engineIconInvalid", "{body}");
    }
    // A file is the one form that comes without a fetch: its base64 is a picture, and it is kept as one.
    let encoded = Base64Std::encode(&picture(2));
    assert!(matches!(read(&json!({"icon": {"data": encoded}})).unwrap(), IconGiven::Chosen(EngineIcon::Image(_))));
}

#[test]
fn an_address_is_taken_in_the_editor_and_refused_when_adding_an_engine() {
    let (address, _asked) = stand_in(vec![("/logo.png", "200 OK", "", picture(2))]);
    let (http, clock) = clock();
    let asked = json!({"icon": {"url": format!("{address}/logo.png")}});
    // The editor of an engine fetches it and keeps it.
    assert!(matches!(
        IconGiven::of(&asked, &http, clock.as_ref(), ByAddress::Editor).unwrap(),
        IconGiven::Chosen(EngineIcon::Image(_))
    ));
    // Adding the same engine with the same body is refused by its own key: the rule is the controller's, not the page's.
    assert_eq!(key(IconGiven::of(&asked, &http, clock.as_ref(), ByAddress::Adding).unwrap_err()), "engineIconUrlAdded");
    // A person who chose the way «by address» and wrote nothing is told about an address, and not let through as silence.
    for empty in [json!({"icon": {"url": ""}}), json!({"icon": {"url": "   "}}), json!({"icon": {"url": null}})] {
        assert_eq!(
            key(IconGiven::of(&empty, &http, clock.as_ref(), ByAddress::Editor).unwrap_err()),
            "engineIconUrlHttp",
            "{empty}"
        );
    }
}

#[test]
fn an_address_the_caravan_will_not_knock_on_is_refused_before_anything_is_asked() {
    let (address, asked) = stand_in(vec![("/logo.png", "200 OK", "", picture(2))]);
    let (http, clock) = clock();
    let bad = [
        address.replace("http://", "ftp://"),
        format!("{address}\u{0}/logo.png"),
        format!("{address}/logo.png user"),
        format!("{address}/logo.png\r\nX: injected"),
        format!("{address}/logo.png\t"),
        format!("{address}:0/logo.png"),
        "https://".to_string(),
        "https:///logo.png".to_string(),
        "https://user:password@example.org/logo.png".to_string(),
        "http://user@example.org/logo.png".to_string(),
        "https://example.org:notaport/logo.png".to_string(),
        format!("https://example.org/{}", "a".repeat(2048)),
    ];
    for written in bad {
        assert_eq!(
            key(EngineIconDownload::bytes(&http, clock.as_ref(), &written).unwrap_err()),
            "engineIconUrlHttp",
            "{written}"
        );
    }
    assert!(asked.try_recv().is_err(), "not one request went out to any of them");
}

#[test]
fn an_address_is_read_whatever_way_it_is_written_and_its_mark_is_never_sent() {
    let (address, asked) = stand_in(vec![("/logo.png?x=1:2@3", "200 OK", "", picture(2))]);
    let (http, clock) = clock();
    // The scheme in any case, the tail behind `#` cut off, a colon and an `@` of the query behind the authority: all one picture.
    let written = format!("HTTP://{}{}#the-tail", address.strip_prefix("http://").unwrap(), "/logo.png?x=1:2@3");
    assert_eq!(EngineIconDownload::bytes(&http, clock.as_ref(), &written).unwrap(), picture(2));
    let head = asked.recv().unwrap();
    assert_eq!(head, "/logo.png?x=1:2@3", "the path the server was asked for, and no mark of it");
}

/// The port a scheme already has is not written into the address a request is made to (#723, the reader's word of 18.12): a `Host`
/// of `example.org:443` is answered with an error or a redirect by relays and load-spreaders, and a redirect is read by this same
/// code, so the refusal would count forwards the operator's address never sent. The port read is kept inside the address, and the
/// connection still goes to it: the client takes a port of the scheme it was never told.
#[test]
fn the_port_a_scheme_already_has_is_not_written_into_the_address() {
    for (written, asked) in [
        ("https://example.org/logo.png", "https://example.org/logo.png"),
        ("https://example.org:443/logo.png", "https://example.org/logo.png"),
        ("http://example.org/logo.png", "http://example.org/logo.png"),
        ("http://example.org:80/logo.png", "http://example.org/logo.png"),
        ("http://example.org:8080/logo.png", "http://example.org:8080/logo.png"),
        // A tail that is only a query needs the slash that keeps it apart from the node.
        ("https://example.org?size=128", "https://example.org/?size=128"),
        ("http://example.org:8080?size=128", "http://example.org:8080/?size=128"),
    ] {
        assert_eq!(Address::read(written).unwrap().request(), asked, "{written}");
    }
}

/// The closing bracket belongs to a node in brackets (#723, the reader's word of 18.12): `[::1` names no node, and an address put
/// together from it was broken and refused as an address. A domain without brackets is read as it was read before.
#[test]
fn a_node_in_brackets_keeps_its_closing_bracket() {
    for (written, asked) in [
        ("http://[::1]:8080/logo.png", "http://[::1]:8080/logo.png"),
        ("http://[::1]/logo.png", "http://[::1]/logo.png"),
        ("https://[2001:db8::7]:8443/logo.png", "https://[2001:db8::7]:8443/logo.png"),
        ("https://[2001:db8::7]/logo.png", "https://[2001:db8::7]/logo.png"),
        ("https://example.org:8443/logo.png", "https://example.org:8443/logo.png"),
        ("https://example.org/logo.png", "https://example.org/logo.png"),
    ] {
        assert_eq!(Address::read(written).unwrap().request(), asked, "{written}");
    }
}

#[test]
fn a_redirect_is_taken_up_to_three_times_and_no_further() {
    let (address, asked) = stand_in(vec![
        ("/one", "302 Found", "Location: /two\r\n", vec![]),
        ("/two", "301 Moved Permanently", "Location: /three\r\n", vec![]),
        ("/three", "307 Temporary Redirect", "Location: /logo.png\r\n", vec![]),
        ("/round", "302 Found", "Location: /round\r\n", vec![]),
        ("/out", "302 Found", "Location: ftp://example.org/logo.png\r\n", vec![]),
        ("/nowhere", "303 See Other", "", vec![]),
        ("/logo.png", "200 OK", "", picture(2)),
    ]);
    let (http, clock) = clock();
    let got = |path: &str| EngineIconDownload::bytes(&http, clock.as_ref(), &format!("{address}{path}"));
    assert_eq!(got("/one").unwrap(), picture(2));
    for path in ["/one", "/two", "/three", "/logo.png"] {
        assert_eq!(asked.recv().unwrap(), path, "the three redirects and the picture");
    }
    // The fourth redirect is refused, and no fourth-and-fifth request goes out behind it.
    assert_eq!(key(got("/round").unwrap_err()), "engineIconUrlRedirects");
    for _ in 0..=3 {
        assert_eq!(asked.recv().unwrap(), "/round", "three redirects are taken, the fourth asks nothing");
    }
    assert!(asked.try_recv().is_err(), "waiting ends with the fourth redirect, whatever it would answer next");
    assert_eq!(key(got("/out").unwrap_err()), "engineIconUrlHttp", "the address of a redirect is read by the same rule");
    assert_eq!(asked.recv().unwrap(), "/out");
    assert_eq!(key(got("/nowhere").unwrap_err()), "engineIconUrlStatus", "a move that says nowhere is not a picture");
    assert_eq!(asked.recv().unwrap(), "/nowhere");
}

#[test]
fn an_answer_that_is_not_a_picture_names_its_own_number() {
    let (address, _asked) = stand_in(vec![
        ("/gone", "404 Not Found", "", b"the file is not here".to_vec()),
        ("/empty", "204 No Content", "", vec![]),
        ("/broken", "500 Internal Server Error", "", b"our server is ill".to_vec()),
        ("/html", "200 OK", "Content-Type: text/html\r\n", b"<html><body>no picture</body></html>".to_vec()),
    ]);
    let (http, clock) = clock();
    for (path, code) in [("/gone", "404"), ("/empty", "204"), ("/broken", "500")] {
        let error = EngineIconDownload::bytes(&http, clock.as_ref(), &format!("{address}{path}")).unwrap_err();
        let said = error.said.unwrap();
        assert_eq!(said.key, "engineIconUrlStatus");
        assert_eq!(said.params["code"], code, "{path} is the code the words say");
        assert!(!error.message.contains("not here") && !error.message.contains("ill"), "the answer's own words stay out");
    }
    // A code of 200 is no warrant: the bytes decide, and these are not a picture.
    let asked = json!({"icon": {"url": format!("{address}/html")}});
    assert_eq!(key(IconGiven::of(&asked, &http, clock.as_ref(), ByAddress::Editor).unwrap_err()), "engineIconInvalid");
}

#[test]
fn a_picture_bigger_than_the_ceiling_is_refused_and_not_cut() {
    let (address, _asked) = stand_in(vec![("/big", "200 OK", "", vec![7; EngineIconDownload::BYTES + 1])]);
    let (http, clock) = clock();
    let error = EngineIconDownload::bytes(&http, clock.as_ref(), &format!("{address}/big")).unwrap_err();
    let said = error.said.unwrap();
    assert_eq!(said.key, "engineIconUrlBig");
    assert_eq!(said.params["mib"], "2", "the words say the size, and not that the picture is corrupt");
}

#[test]
fn a_fetch_that_has_waited_its_time_stops_without_asking() {
    let (address, asked) = stand_in(vec![("/logo.png", "200 OK", "", picture(2))]);
    let (http, clock) = clock();
    clock.each_look_takes(20);
    let error = EngineIconDownload::bytes(&http, clock.as_ref(), &format!("{address}/logo.png")).unwrap_err();
    let said = error.said.unwrap();
    assert_eq!(said.key, "engineIconUrlTimeout");
    assert!(
        said.params["seconds"].parse::<i64>().unwrap() >= 15,
        "the refusal says how long it waited: {}",
        said.params["seconds"]
    );
    assert!(asked.try_recv().is_err(), "the time was spent before the first request went out");
}

#[test]
fn the_time_of_the_whole_fetch_is_asked_again_after_every_redirect() {
    // Eight seconds for every look at the clock: the first hop is made, and before the second one the fetch notices it is out of time.
    let (address, asked) =
        stand_in(vec![("/one", "302 Found", "Location: /two\r\n", vec![]), ("/two", "200 OK", "", picture(2))]);
    let (http, clock) = clock();
    clock.each_look_takes(8);
    assert_eq!(
        key(EngineIconDownload::bytes(&http, clock.as_ref(), &format!("{address}/one")).unwrap_err()),
        "engineIconUrlTimeout"
    );
    assert_eq!(asked.recv().unwrap(), "/one", "the second request was never made");
    assert!(asked.try_recv().is_err());
}
