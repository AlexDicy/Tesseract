use std::io::{BufRead, Seek};

use exif::{Exif, In, Reader, Tag, Value};
use tesseract_core::Location;

/// Where the photo was taken. Many photos do not say, and some say it wrongly.
pub fn read(mut photo: impl BufRead + Seek) -> Option<Location> {
    location(&Reader::new().read_from_container(&mut photo).ok()?)
}

fn location(exif: &Exif) -> Option<Location> {
    let latitude = degrees(exif, Tag::GPSLatitude, Tag::GPSLatitudeRef, b'S')?;
    let longitude = degrees(exif, Tag::GPSLongitude, Tag::GPSLongitudeRef, b'W')?;
    // Some cameras write zeros while they are still searching.
    if latitude == 0.0 && longitude == 0.0 {
        return None;
    }
    Location::new(latitude, longitude).ok()
}

fn degrees(exif: &Exif, tag: Tag, direction: Tag, negative: u8) -> Option<f64> {
    let Value::Rational(parts) = &exif.get_field(tag, In::PRIMARY)?.value else { return None };
    let [degrees, minutes, seconds] = parts[..] else { return None };
    let value = degrees.to_f64() + minutes.to_f64() / 60.0 + seconds.to_f64() / 3_600.0;
    let Value::Ascii(direction) = &exif.get_field(direction, In::PRIMARY)?.value else {
        return None;
    };
    let is_negative = direction.first()?.first()? == &negative;
    Some(if is_negative { -value } else { value })
}
