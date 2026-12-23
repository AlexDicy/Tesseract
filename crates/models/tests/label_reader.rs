use std::path::PathBuf;

use tesseract_core::{Pixels, TextReader, serial_numbers};
use tesseract_models::{LabelReader, Settings};

#[test]
#[ignore = "downloads the model"]
fn reads_the_serial_number_on_a_turned_label() {
    let reader = LabelReader::new(Settings {
        directory: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/models"),
        onnx_runtime: std::env::var_os("ORT_DYLIB_PATH").expect("ORT_DYLIB_PATH is set").into(),
        threads: 4,
    });
    let photo = image::load_from_memory(include_bytes!("label.jpg")).unwrap().into_rgb8();
    let (width, height) = photo.dimensions();
    let lines = reader.read(Pixels { width, height, values: photo.as_raw() }).unwrap();
    assert_eq!(serial_numbers(&lines), ["4711-AB1234"], "{lines:?}");
}
