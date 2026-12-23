//! Finds serial numbers in the text of a label.

use std::sync::LazyLock;

use regex::Regex;

use crate::words::fold;

const MIN_CHARS: usize = 4;
const MAX_CHARS: usize = 30;

/// Text in a photo, in pixels. The angle is how far it is turned clockwise, in radians.
#[derive(Clone, Debug, PartialEq)]
pub struct TextLine {
    pub text: String,
    pub center: (f32, f32),
    pub width: f32,
    pub height: f32,
    pub angle: f32,
}

/// English, German, Italian, French and Spanish. The reader knows no accents.
static LABEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?x)(?:^|[^A-Za-z0-9])
        (?: S/NO | S/N | S\.N\. | SN
          | (?i: serial(?:e|nummer)? | seriennummer | ser[.\ ]*(?:no|nr|\#)
          | n[a-z.]*\W*(?:d[ie])?\W*s.?rie | matricola | imei ) )
        (?i: [\s.:;\#/-]* (?: number | numero | nummer | num | no | nr | n )\b )?",
    )
    .expect("the pattern is valid")
});

static VALUE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[\s.:;#/-]*([A-Za-z0-9][A-Za-z0-9./-]*(?: [A-Za-z./-]*\d[A-Za-z0-9./-]*)*)")
        .expect("the pattern is valid")
});

/// Only what a label names as a serial number. Other text could be a password.
pub fn serial_numbers(lines: &[TextLine]) -> Vec<String> {
    let mut found = Vec::new();
    for line in lines {
        let Some(rest) = after_label(&line.text) else { continue };
        let number = match value(rest) {
            Some(number) => Some(number),
            None if fold(rest).len() < MIN_CHARS => beside(line, lines),
            None => None,
        };
        if let Some(number) = number.filter(|number| !found.contains(number)) {
            found.push(number);
        }
    }
    found
}

fn after_label(text: &str) -> Option<&str> {
    let rest = &text[LABEL.find(text)?.end()..];
    // Otherwise it is only the start of another word.
    (!rest.starts_with(|c: char| c.is_alphabetic())).then_some(rest)
}

fn value(text: &str) -> Option<String> {
    let value = VALUE.captures(text)?.get(1)?.as_str().trim_end_matches([' ', '.', '-', '/']);
    let length = fold(value).len();
    let is_likely = (MIN_CHARS..=MAX_CHARS).contains(&length) && count_digits(value) > 0;
    is_likely.then(|| value.to_owned())
}

/// Labels often have the number in a box to the right or below, and rarely above.
fn beside(label: &TextLine, lines: &[TextLine]) -> Option<String> {
    let (sin, cos) = label.angle.sin_cos();
    let candidates = lines.iter().filter_map(|line| {
        let number = value(&line.text)?;
        let length = fold(&line.text).len();
        let is_number = length <= fold(&number).len() + 2 && count_digits(&number) * 4 >= length;
        if !is_number || after_label(&line.text).is_some() {
            return None;
        }
        // As seen when the label is held straight.
        let (x, y) = (line.center.0 - label.center.0, line.center.1 - label.center.1);
        let (right, down) = (x * cos + y * sin, y * cos - x * sin);
        let height = label.height.max(line.height);
        let gap = (right - (label.width + line.width) / 2.0) / height;
        let down = down / height;
        let distance = if down.abs() < 0.6 && (-1.0..12.0).contains(&gap) {
            gap.max(0.0) / 2.0
        } else if gap < 0.0 && right.abs() < (label.width + line.width) / 2.0 {
            match down {
                0.0..3.0 => 1.0 + down,
                -2.0..0.0 => 4.0 - down,
                _ => return None,
            }
        } else {
            return None;
        };
        Some((distance, number))
    });
    candidates.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, number)| number)
}

fn count_digits(text: &str) -> usize {
    text.chars().filter(char::is_ascii_digit).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str, x: f32, y: f32) -> TextLine {
        let width = text.len() as f32 * 10.0;
        TextLine {
            text: text.to_owned(),
            center: (x + width / 2.0, y),
            width,
            height: 20.0,
            angle: 0.0,
        }
    }

    #[test]
    fn finds_the_number_after_its_label() {
        for (text, number) in [
            ("S/N: 85001802", "85001802"),
            ("SN2051003072", "2051003072"),
            ("(S) Serial No. HJML6JLGJKM9", "HJML6JLGJKM9"),
            ("Numero di serie 12 345 AB", "12 345"),
            ("Matricola: 0304-6645", "0304-6645"),
            ("SERIAL120712", "120712"),
        ] {
            assert_eq!(serial_numbers(&[line(text, 0.0, 0.0)]), [number], "{text}");
        }
    }

    #[test]
    fn finds_the_number_beside_or_below_its_label() {
        let serial = line("Serial No.", 0.0, 100.0);
        let model = [line("Model", 0.0, 60.0), line("D-100", 150.0, 60.0)];
        let right = line("4711-AB", 150.0, 102.0);
        let below = line("0815-CD", 0.0, 130.0);
        let mut label = [&model[..], &[serial, below]].concat();
        assert_eq!(serial_numbers(&label), ["0815-CD"]);
        label.push(right);
        assert_eq!(serial_numbers(&label), ["4711-AB"]);

        // Turned upside down.
        for line in &mut label {
            line.center = (-line.center.0, -line.center.1);
            line.angle = std::f32::consts::PI;
        }
        assert_eq!(serial_numbers(&label), ["4711-AB"]);
    }

    #[test]
    fn leaves_out_everything_else() {
        for text in ["Wi-Fi key: a1b2c3d4", "SNACK 1234", "Serial No.", "Series 5000"] {
            assert!(serial_numbers(&[line(text, 0.0, 0.0)]).is_empty(), "{text}");
        }
    }
}
