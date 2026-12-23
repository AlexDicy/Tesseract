use crate::{Result, TextLine};

/// Rows of red, green and blue.
#[derive(Clone, Copy)]
pub struct Pixels<'a> {
    pub width: u32,
    pub height: u32,
    pub values: &'a [u8],
}

/// Reads printed text. Both functions block, and may take seconds.
pub trait TextReader: Send + Sync {
    /// Gets what is needed to read, such as a model.
    fn prepare(&self) -> Result<()>;
    fn read(&self, photo: Pixels<'_>) -> Result<Vec<TextLine>>;
}
