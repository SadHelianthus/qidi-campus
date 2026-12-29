// A single in-memory image. No file paths, photos library or network access.
import Foundation
import Vision
import ImageIO

struct TextLine: Codable {
    let text: String
    let confidence: Float
    let box: [CGFloat]
    let barcode: Bool
    init(_ text: String, _ score: Float, _ rect: CGRect, _ barcode: Bool) {
        self.text = text
        self.confidence = score
        self.box = [rect.minX, 1 - rect.maxY, rect.width, rect.height]
        self.barcode = barcode
    }
}

let data = FileHandle.standardInput.readDataToEndOfFile()
guard let source = CGImageSourceCreateWithData(data as CFData, nil),
      let image = CGImageSourceCreateThumbnailAtIndex(source, 0, [
        kCGImageSourceCreateThumbnailFromImageAlways: true,
        kCGImageSourceThumbnailMaxPixelSize: 2500,
        kCGImageSourceCreateThumbnailWithTransform: true
      ] as CFDictionary) else { exit(2) }
let ocr = VNRecognizeTextRequest()
ocr.recognitionLevel = .accurate
ocr.recognitionLanguages = ["zh-Hans", "en-US"]
ocr.usesLanguageCorrection = false
let codes = VNDetectBarcodesRequest()
do {
    try VNImageRequestHandler(cgImage: image).perform([ocr, codes])
    let strings = (ocr.results ?? []).compactMap { observation -> TextLine? in
        guard let match = observation.topCandidates(1).first else {return nil}
        return TextLine(match.string, match.confidence, observation.boundingBox, false)
    }
    let symbols = (codes.results ?? []).compactMap { item -> TextLine? in
        guard let match = item.payloadStringValue else {return nil}
        return TextLine(match, item.confidence, item.boundingBox, true)
    }
    FileHandle.standardOutput.write(try JSONEncoder().encode(Array((symbols + strings).prefix(128))))
} catch { exit(3) }
