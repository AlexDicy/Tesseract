use tesseract_core::{Error, FoundCode, Result};

use crate::copies::decode;

/// QR codes, barcodes and the like. Only the pixels reach the C++ library, never the file.
pub fn read(photo: &[u8]) -> Result<Vec<FoundCode>> {
    let pixels = decode(photo)?.0.into_luma8();
    let codes = zxingcpp::read().from(&pixels).map_err(Error::storage)?;
    // Others contain bytes that only mean something to a program.
    let codes = codes.iter().filter(|code| code.content_type() != zxingcpp::ContentType::Binary);
    Ok(codes
        .map(|code| FoundCode { format: code.format().to_string(), text: code.text() })
        .collect())
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use image::{GrayImage, ImageFormat, imageops};
    use zxingcpp::BarcodeFormat;

    use super::*;

    #[test]
    fn reads_every_code_in_a_photo() {
        let mut photo = GrayImage::from_pixel(900, 700, image::Luma([200]));
        for (format, text, position) in [
            (BarcodeFormat::QRCode, "https://example.com/manual", (50, 50)),
            (BarcodeFormat::EAN13, "8001916002326", (400, 100)),
            (BarcodeFormat::Code128, "SN-4711-AB", (100, 450)),
        ] {
            let code = zxingcpp::create(format).from_str(text).unwrap();
            let code = code.to_image_with(&zxingcpp::write().scale(3)).unwrap();
            let code = GrayImage::from(&code);
            imageops::replace(&mut photo, &code, position.0, position.1);
        }
        let photo = imageops::rotate90(&photo);
        let mut file = Cursor::new(Vec::new());
        photo.write_to(&mut file, ImageFormat::Jpeg).unwrap();

        let mut codes = read(file.get_ref()).unwrap();
        codes.sort_by(|a, b| a.format.cmp(&b.format));
        let codes = Vec::from_iter(codes.iter().map(|code| (&*code.format, &*code.text)));
        let expected = [
            ("Code 128", "SN-4711-AB"),
            ("EAN-13", "8001916002326"),
            ("QR Code", "https://example.com/manual"),
        ];
        assert_eq!(codes, expected);
    }
}
