//! Long lists, which are read page by page.

use tesseract_core::RecordPosition;
use time::OffsetDateTime;

use crate::error::{ApiError, Result};

pub const MAX_PAGE: u32 = 100;
const DEFAULT_PAGE: u32 = 50;

/// What was asked for.
pub struct Page {
    pub after: Option<RecordPosition>,
    size: u32,
}

impl Page {
    pub fn new(after: Option<&str>, size: Option<u32>) -> Result<Self> {
        let after = after.map(decode_position).transpose()?;
        Ok(Self { after, size: size.unwrap_or(DEFAULT_PAGE).clamp(1, MAX_PAGE) })
    }

    /// How many to read. One more tells whether there is another page.
    pub fn limit(&self) -> u32 {
        self.size + 1
    }

    /// The page, and where the next one starts if there is one.
    pub fn split<Read, Shown: From<Read>>(
        &self,
        mut found: Vec<Read>,
        position: impl Fn(&Read) -> RecordPosition,
    ) -> (Vec<Shown>, Option<String>) {
        let size = self.size as usize;
        let has_more = found.len() > size;
        found.truncate(size);
        let last = found.last().filter(|_| has_more);
        let next = last.map(|last| encode_position(position(last)));
        (found.into_iter().map(Into::into).collect(), next)
    }
}

fn encode_position(RecordPosition { time, id }: RecordPosition) -> String {
    format!("{}_{id}", time.unix_timestamp_nanos())
}

fn decode_position(text: &str) -> Result<RecordPosition> {
    let position = text.split_once('_').and_then(|(nanoseconds, id)| {
        let time = OffsetDateTime::from_unix_timestamp_nanos(nanoseconds.parse().ok()?);
        Some(RecordPosition { time: time.ok()?, id: id.parse().ok()? })
    });
    position.ok_or_else(|| ApiError::InvalidRequest("this is not the start of a page".to_owned()))
}
