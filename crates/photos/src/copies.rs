//! Smaller copies of a photo. They keep its colours, but nothing else that the camera saved.

use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ImageDecoder, ImageEncoder, ImageError, ImageReader};
use tesseract_core::{Error, Result};

const SMALL_SIDE: u32 = 320;
const LARGE_SIDE: u32 = 1_600;
const QUALITY: u8 = 82;
/// Small print stays readable longer with more pixels than with a better quality.
const APP_QUALITY: u8 = 60;
/// Becomes 147,000 characters of base64. claude.ai accepts about 150,000 in an answer.
const MAX_APP_BYTES: usize = 110_000;
const APP_SIDES: [u32; 5] = [LARGE_SIDE, 1_280, 1_024, 768, 512];
/// Enough for about 85 megapixels.
const MAX_MEMORY: u64 = 256 * 1024 * 1024;

pub struct Copies {
    pub small: Vec<u8>,
    pub large: Vec<u8>,
}

pub fn make(photo: &[u8]) -> Result<Copies> {
    let (photo, colours) = decode(photo)?;
    let encode =
        |photo: &DynamicImage| encode(photo, QUALITY, colours.as_deref()).map_err(Error::storage);

    let large = shrink(photo, LARGE_SIDE);
    let copy = encode(&large)?;
    Ok(Copies { large: copy, small: encode(&shrink(large, SMALL_SIDE))? })
}

/// The largest copy of a copy that an AI app accepts. Without the colour profile, which may be
/// larger than the photo itself.
pub fn make_for_app(large: &[u8]) -> Result<Vec<u8>> {
    let (mut photo, _) = decode(large)?;
    let mut copy = Vec::new();
    for side in APP_SIDES {
        photo = shrink(photo, side);
        copy = encode(&photo, APP_QUALITY, None).map_err(Error::storage)?;
        if copy.len() <= MAX_APP_BYTES {
            break;
        }
    }
    Ok(copy)
}

/// The upright photo, and the colour profile that its colours are meant for.
pub fn decode(photo: &[u8]) -> Result<(DynamicImage, Option<Vec<u8>>)> {
    let reader = ImageReader::new(Cursor::new(photo)).with_guessed_format();
    let decoder = reader.map_err(Error::storage)?.into_decoder();
    let mut decoder = decoder.map_err(|_| Error::UnsupportedPhoto)?;
    if decoder.total_bytes() > MAX_MEMORY {
        return Err(Error::Invalid("the photo has too many pixels"));
    }
    let mut decode = || {
        let orientation = decoder.orientation()?;
        let colours = decoder.icc_profile()?;
        Ok((orientation, colours))
    };
    let (orientation, colours) = decode().map_err(|_: ImageError| Error::UnsupportedPhoto)?;
    let mut photo = DynamicImage::from_decoder(decoder).map_err(|_| Error::UnsupportedPhoto)?;
    photo.apply_orientation(orientation);
    Ok((photo, colours))
}

pub fn shrink(photo: DynamicImage, side: u32) -> DynamicImage {
    if photo.width().max(photo.height()) > side { photo.thumbnail(side, side) } else { photo }
}

fn encode(
    photo: &DynamicImage,
    quality: u8,
    colours: Option<&[u8]>,
) -> image::ImageResult<Vec<u8>> {
    let mut encoded = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut encoded, quality);
    if let Some(colours) = colours {
        encoder.set_icc_profile(colours.to_vec()).map_err(ImageError::Unsupported)?;
    }
    photo.to_rgb8().write_with_encoder(encoder)?;
    Ok(encoded)
}

#[cfg(test)]
pub mod tests {
    use exif::experimental::Writer;
    use exif::{Field, In, Rational, Tag, Value};
    use image::{ImageFormat, RgbImage};

    use super::*;
    use crate::location;

    pub fn jpeg(width: u32, height: u32) -> Vec<u8> {
        encode(&RgbImage::new(width, height).into(), QUALITY, Some(b"colours")).unwrap()
    }

    /// As phones save it when they are held upright: turned to the side, with a note to turn it
    /// back.
    fn jpeg_from_phone() -> Vec<u8> {
        let degrees = |parts: [u32; 3]| {
            Value::Rational(parts.map(|part| Rational { num: part, denom: 1 }).to_vec())
        };
        let text = |text: &str| Value::Ascii(vec![text.as_bytes().to_vec()]);
        let fields = [
            (Tag::Orientation, Value::Short(vec![6])),
            (Tag::GPSLatitude, degrees([10, 30, 0])),
            (Tag::GPSLatitudeRef, text("S")),
            (Tag::GPSLongitude, degrees([20, 0, 36])),
            (Tag::GPSLongitudeRef, text("E")),
        ];
        let fields = fields.map(|(tag, value)| Field { tag, ifd_num: In::PRIMARY, value });
        let mut writer = Writer::new();
        fields.iter().for_each(|field| writer.push_field(field));
        let mut exif = Cursor::new(Vec::new());
        writer.write(&mut exif, false).unwrap();

        let mut photo = Vec::new();
        let mut encoder = JpegEncoder::new(&mut photo);
        encoder.set_exif_metadata(exif.into_inner()).unwrap();
        RgbImage::new(2_000, 1_000).write_with_encoder(encoder).unwrap();
        photo
    }

    #[test]
    fn copies_are_upright_and_without_a_location() {
        let photo = jpeg_from_phone();
        let taken_at = location::read(Cursor::new(&photo)).unwrap();
        assert_eq!((taken_at.latitude(), taken_at.longitude()), (-10.5, 20.01));

        let Copies { small, large } = make(&photo).unwrap();
        for (copy, size) in [(small, (160, 320)), (large, (800, 1_600))] {
            let decoded = image::load_from_memory(&copy).unwrap();
            assert_eq!((decoded.width(), decoded.height()), size);
            assert_eq!(location::read(Cursor::new(copy)), None);
        }
    }

    #[test]
    fn copies_keep_the_colour_profile_and_are_never_larger() {
        let copies = make(&jpeg(40, 20)).unwrap();
        let mut decoder = ImageReader::with_format(Cursor::new(copies.large), ImageFormat::Jpeg)
            .into_decoder()
            .unwrap();
        assert_eq!(decoder.dimensions(), (40, 20));
        assert_eq!(decoder.icc_profile().unwrap().unwrap(), b"colours");
    }

    #[test]
    fn copies_for_apps_are_small_files() {
        let plain = make_for_app(&jpeg(1_600, 800)).unwrap();
        assert_eq!(image::load_from_memory(&plain).unwrap().width(), 1_600);

        let noise = RgbImage::from_fn(1_600, 1_200, |x, y| {
            image::Rgb(
                (x * 7_919 + y * 104_729).wrapping_mul(2_654_435_761).to_be_bytes()[..3]
                    .try_into()
                    .unwrap(),
            )
        });
        let detailed = encode(&noise.into(), QUALITY, None).unwrap();
        assert!(detailed.len() > MAX_APP_BYTES);
        assert!(make_for_app(&detailed).unwrap().len() <= MAX_APP_BYTES);
    }

    #[test]
    fn refuses_other_files() {
        assert!(matches!(make(b"%PDF-1.7"), Err(Error::UnsupportedPhoto)));
    }
}
