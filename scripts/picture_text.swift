// The words on pictures, read by macOS Vision for scripts/public_picture_text.py (issue #657). macOS only: Vision is not on Linux.
//
//   swift scripts/picture_text.swift read <picture>...      a line `path<TAB>words` for every line read on each picture, and
//                                                           `path<TAB>!unread <why>` for a picture that could not be read
//   swift scripts/picture_text.swift draw <out.png> <words>  draws the words black on white: the pictures the test reads
import CoreGraphics
import CoreText
import Foundation
import ImageIO
import UniformTypeIdentifiers
import Vision

func read(_ paths: [String]) {
    for path in paths {
        guard let source = CGImageSourceCreateWithURL(URL(fileURLWithPath: path) as CFURL, nil),
              let image = CGImageSourceCreateImageAtIndex(source, 0, nil) else {
            print("\(path)\t!unread ImageIO cannot open it")
            continue
        }
        let request = VNRecognizeTextRequest()
        request.recognitionLevel = .accurate
        // Both alphabets, so that a Russian line is read as Russian letters and not taken for Latin look-alikes.
        request.recognitionLanguages = ["en-US", "ru-RU"]
        request.usesLanguageCorrection = false
        do {
            try VNImageRequestHandler(cgImage: image, options: [:]).perform([request])
        } catch {
            print("\(path)\t!unread \(error)")
            continue
        }
        for observation in request.results ?? [] {
            if let top = observation.topCandidates(1).first { print("\(path)\t\(top.string)") }
        }
    }
}

func draw(_ out: String, _ words: String) -> Int32 {
    let width = 1200, height = 160
    guard let context = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: 0,
                                  space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else {
        return 1
    }
    context.setFillColor(CGColor(red: 1, green: 1, blue: 1, alpha: 1))
    context.fill(CGRect(x: 0, y: 0, width: width, height: height))
    let font = CTFontCreateWithName("Helvetica" as CFString, 56, nil)
    let text = NSAttributedString(string: words, attributes: [
        NSAttributedString.Key(kCTFontAttributeName as String): font,
        NSAttributedString.Key(kCTForegroundColorAttributeName as String): CGColor(red: 0, green: 0, blue: 0, alpha: 1),
    ])
    context.textPosition = CGPoint(x: 30, y: 55)
    CTLineDraw(CTLineCreateWithAttributedString(text), context)
    guard let image = context.makeImage(),
          let file = CGImageDestinationCreateWithURL(URL(fileURLWithPath: out) as CFURL, UTType.png.identifier as CFString, 1, nil) else {
        return 1
    }
    CGImageDestinationAddImage(file, image, nil)
    return CGImageDestinationFinalize(file) ? 0 : 1
}

let arguments = Array(CommandLine.arguments.dropFirst())
switch arguments.first {
case "read":
    read(Array(arguments.dropFirst()))
case "draw" where arguments.count == 3:
    exit(draw(arguments[1], arguments[2]))
default:
    FileHandle.standardError.write("usage: picture_text.swift read <picture>... | draw <out.png> <words>\n".data(using: .utf8)!)
    exit(2)
}
