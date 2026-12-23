mod regions;

use std::path::PathBuf;

use image::imageops::{FilterType, resize};
use image::{ImageBuffer, Rgb, RgbImage};
use ort::ep;
use ort::session::Session;
use ort::value::TensorRef;
use tesseract_core::{Pixels, Result, TextLine, TextReader};

use self::regions::{Region, regions};
use crate::files::ModelFile;
use crate::runtime::{AnyError, Settings, failure};

const DETECTOR: ModelFile = ModelFile {
    name: "pp-ocrv6-tiny-det.onnx",
    url: "https://huggingface.co/PaddlePaddle/PP-OCRv6_tiny_det_onnx/resolve/2ba1506c0380b8f0b03dd142459aac66d4421f6c/inference.onnx",
    sha256: "193bab7a04fca699a6c82e6abb5b81bdb28177f0abd4062552b04908dafb19f8",
};
const RECOGNIZER: ModelFile = ModelFile {
    name: "pp-ocrv6-small-rec.onnx",
    url: "https://huggingface.co/PaddlePaddle/PP-OCRv6_small_rec_onnx/resolve/b8f84f0b80c529de40b4fbb3544b84fa7233a513/inference.onnx",
    sha256: "5435fd747c9e0efe15a96d0b378d5bd157e9492ed8fd80edf08f30d02fa24634",
};

/// The first characters that the recognizer knows, after one that means nothing. We ignore the
/// thousands of others, except for the space, which is the last one.
const CHARACTERS: &[u8] = b"!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~\
    0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

/// Larger photos took more time and memory in our tests, but gave no better results.
const DETECTOR_SIDE: u32 = 1_280;
/// The detector needs sides that are a multiple of this.
const DETECTOR_STEP: u32 = 32;
const LINE_HEIGHT: u32 = 48;
const MAX_LINE_WIDTH: u32 = 3_200;
/// A page of a newspaper would take minutes.
const MAX_LINES: usize = 300;
/// Below this, the line may be upside down.
const SURE: f32 = 0.9;
const MIN_CONFIDENCE: f32 = 0.8;

/// Reads the text on labels with [PP-OCRv6](https://github.com/PaddlePaddle/PaddleOCR).
///
/// The models are only in memory while a photo is read.
pub struct LabelReader {
    settings: Settings,
}

impl LabelReader {
    pub fn new(settings: Settings) -> Self {
        Self { settings }
    }

    fn files(&self) -> std::result::Result<[PathBuf; 2], AnyError> {
        let directory = &self.settings.directory;
        Ok([DETECTOR.ensure(directory)?, RECOGNIZER.ensure(directory)?])
    }

    fn read_lines(&self, photo: &Photo<'_>) -> std::result::Result<Vec<TextLine>, AnyError> {
        let [detector, recognizer] = self.files()?;
        let mut regions = detect(&mut self.session(detector)?, photo)?;
        regions.truncate(MAX_LINES);
        let mut recognizer = self.session(recognizer)?;
        let mut lines = Vec::new();
        for region in regions {
            let (mut text, mut confidence) = recognize(&mut recognizer, photo, &region)?;
            let mut angle = region.angle;
            if confidence < SURE {
                let turned = Region { angle: angle + std::f32::consts::PI, ..region };
                let other = recognize(&mut recognizer, photo, &turned)?;
                if other.1 > confidence {
                    (text, confidence) = other;
                    angle = turned.angle;
                }
            }
            if confidence >= MIN_CONFIDENCE {
                let Region { center, width, height, .. } = region;
                lines.push(TextLine { text, center, width, height, angle });
            }
        }
        Ok(lines)
    }

    fn session(&self, model: PathBuf) -> std::result::Result<Session, AnyError> {
        // Photos have different sizes, for which it would keep more and more memory.
        let provider = ep::CPU::default().with_arena_allocator(false).build();
        let session = self.settings.session()?.with_execution_providers([provider]);
        let session = session.map_err(|error| error.to_string())?.with_memory_pattern(false);
        Ok(session.map_err(|error| error.to_string())?.commit_from_file(model)?)
    }
}

impl TextReader for LabelReader {
    fn prepare(&self) -> Result<()> {
        self.files().map(drop).map_err(failure)
    }

    fn read(&self, Pixels { width, height, values }: Pixels<'_>) -> Result<Vec<TextLine>> {
        let photo = ImageBuffer::from_raw(width, height, values);
        let lines = photo.ok_or("pixels are missing".into()).and_then(|p| self.read_lines(&p));
        lines.map_err(failure)
    }
}

type Photo<'a> = ImageBuffer<Rgb<u8>, &'a [u8]>;

fn detect(detector: &mut Session, photo: &Photo<'_>) -> std::result::Result<Vec<Region>, AnyError> {
    let (width, height) = photo.dimensions();
    let scale = (DETECTOR_SIDE as f32 / width.max(height) as f32).min(1.0);
    let side = |side: u32| {
        let steps = (side as f32 * scale / DETECTOR_STEP as f32).round() as u32;
        steps.max(1) * DETECTOR_STEP
    };
    let small = resize(photo, side(width), side(height), FilterType::Triangle);
    let input = input(&small, [0.485, 0.456, 0.406], [0.229, 0.224, 0.225]);
    let shape = [1, 3, small.height() as usize, small.width() as usize];
    let outputs = detector.run(ort::inputs![TensorRef::from_array_view((shape, &*input))?])?;
    let (_, map) = outputs[0].try_extract_tensor::<f32>()?;
    let to_photo = (width as f32 / small.width() as f32, height as f32 / small.height() as f32);
    Ok(regions(map, small.width() as usize, to_photo))
}

/// Returns the text, and how sure the model is about it on average.
fn recognize(
    recognizer: &mut Session,
    photo: &Photo<'_>,
    region: &Region,
) -> std::result::Result<(String, f32), AnyError> {
    let line = straighten(photo, region);
    let input = input(&line, [0.5; 3], [0.5; 3]);
    let shape = [1, 3, line.height() as usize, line.width() as usize];
    let outputs = recognizer.run(ort::inputs![TensorRef::from_array_view((shape, &*input))?])?;
    let (shape, scores) = outputs[0].try_extract_tensor::<f32>()?;
    let classes = usize::try_from(shape[2])?;

    let (mut text, mut sum, mut last) = (String::new(), 0.0, 0);
    for scores in scores.chunks_exact(classes) {
        let known = (0..=CHARACTERS.len()).chain([classes - 1]);
        let best = known.max_by(|a, b| scores[*a].total_cmp(&scores[*b])).unwrap_or(0);
        if best != 0 && best != last {
            text.push(CHARACTERS.get(best - 1).map_or(' ', |character| char::from(*character)));
            sum += scores[best];
        }
        last = best;
    }
    let confidence = if text.is_empty() { 0.0 } else { sum / text.len() as f32 };
    Ok((text.trim().to_owned(), confidence))
}

/// All blue values, then green, then red, as in the photos that the models were trained with.
fn input(photo: &RgbImage, mean: [f32; 3], deviation: [f32; 3]) -> Vec<f32> {
    let channel = |channel: usize| {
        photo.pixels().map(move |pixel| {
            (f32::from(pixel[2 - channel]) / 255.0 - mean[channel]) / deviation[channel]
        })
    };
    (0..3).flat_map(channel).collect()
}

/// Cuts a line out of the photo, so that it runs from left to right.
fn straighten(photo: &Photo<'_>, region: &Region) -> RgbImage {
    let scale = region.height / LINE_HEIGHT as f32;
    let width = ((region.width / scale).round() as u32).clamp(LINE_HEIGHT, MAX_LINE_WIDTH);
    let (sin, cos) = region.angle.sin_cos();
    let across = region.width / width as f32;
    RgbImage::from_fn(width, LINE_HEIGHT, |x, y| {
        let right = (x as f32 + 0.5) * across - region.width / 2.0;
        let down = (y as f32 + 0.5) * scale - region.height / 2.0;
        let x = region.center.0 + right * cos - down * sin;
        let y = region.center.1 + right * sin + down * cos;
        blend(photo, x - 0.5, y - 0.5)
    })
}

/// The colour between four pixels. Outside, the edge goes on.
fn blend(photo: &Photo<'_>, x: f32, y: f32) -> Rgb<u8> {
    let (x, y) =
        (x.clamp(0.0, photo.width() as f32 - 1.0), y.clamp(0.0, photo.height() as f32 - 1.0));
    let (left, top) = (x as u32, y as u32);
    let right = (left + 1).min(photo.width() - 1);
    let bottom = (top + 1).min(photo.height() - 1);
    let (dx, dy) = (x.fract(), y.fract());
    let corners = [(left, top), (right, top), (left, bottom), (right, bottom)];
    let corners = corners.map(|(x, y)| photo.get_pixel(x, y));
    Rgb(std::array::from_fn(|channel| {
        let [a, b, c, d] = corners.map(|pixel| f32::from(pixel[channel]));
        let (top, bottom) = (a + (b - a) * dx, c + (d - c) * dx);
        (top + (bottom - top) * dy).round() as u8
    }))
}
