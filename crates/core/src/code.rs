//! QR codes, barcodes and the like that are read from photos, so that an item can be found by its
//! serial number.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;

use crate::retry::retry;
use crate::secrets::{find_secret, gives_access};
use crate::words::{fold, key_words};
use crate::{CodeId, Error, PhotoId, RecordId, Result, Role, Tesseract, WorkspaceAccess};

/// Counted before each attempt, so that a photo on which Tesseract crashes is given up as well.
const MAX_READ_ATTEMPTS: u32 = 3;
/// Longer ones hold documents, such as tickets and certificates.
const MAX_CODE_CHARS: usize = 500;
const MAX_CODES: usize = 20;
/// Shorter parts are in too many codes by chance.
const MIN_PART_CHARS: usize = 4;
/// A pasted document must not become a question with thousands of parts.
const MAX_PARTS: usize = 64;
const MIN_CLEAR_PART_CHARS: usize = 6;

/// Our own label on a box or shelf says where something is, not what it is.
static PLACE_LABEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^https?://[^/]+/places/[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$")
        .expect("the pattern is valid")
});

/// Kept apart from the text and context, which only contain what the person wrote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Code {
    pub id: CodeId,
    /// Such as "QR Code" or "EAN-13".
    pub format: String,
    pub text: String,
}

/// A code as it was read, before it is decided whether to keep it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundCode {
    pub format: String,
    pub text: String,
}

impl Tesseract {
    /// Reads the codes in all photos that were not read yet, and returns how many photos were
    /// read. One that fails does not stop the others, and is tried again by the next call.
    pub async fn read_photos(&self) -> Result<usize> {
        let unread = retry(|| self.storage.unread_photos(MAX_READ_ATTEMPTS)).await?;
        if unread.is_empty() {
            return Ok(0);
        }
        // Not an attempt, because it says nothing about the photos.
        retry(|| self.photos.prepare_to_read()).await?;
        let mut read = 0;
        let mut failure = None;
        for photo in unread {
            retry(|| self.storage.count_read_attempt(photo)).await?;
            match self.read_photo_codes(photo).await {
                Ok(()) => read += 1,
                Err(error) => failure = Some(error),
            }
        }
        failure.map_or(Ok(read), Err)
    }

    async fn read_photo_codes(&self, photo: PhotoId) -> Result<()> {
        let codes = worth_keeping(self.photos.codes(photo).await?);
        retry(|| self.storage.set_codes(photo, &codes)).await
    }

    /// Returns at once if a photo has arrived since the last call.
    pub async fn photo_arrived(&self) {
        self.photo_arrived.notified().await;
    }

    /// What was read from the photos of these records, each text once per record.
    pub async fn codes(
        &self,
        accesses: &[WorkspaceAccess],
        records: &[RecordId],
    ) -> Result<HashMap<RecordId, Vec<Code>>> {
        if accesses.is_empty() || records.is_empty() {
            return Ok(HashMap::new());
        }
        let workspaces = Vec::from_iter(accesses.iter().map(WorkspaceAccess::id));
        let mut codes: HashMap<RecordId, Vec<Code>> = HashMap::new();
        for (record, code) in self.storage.codes(&workspaces, records).await? {
            let known = codes.entry(record).or_default();
            if known.iter().all(|other| other.text != code.text) {
                known.push(code);
            }
        }
        Ok(codes)
    }

    /// It is not read again from the same photos.
    pub async fn remove_code(
        &self,
        access: &WorkspaceAccess,
        record: RecordId,
        code: CodeId,
    ) -> Result<()> {
        access.require(Role::Editor)?;
        let deleted = self.storage.delete_code(access.id(), record, code).await?;
        deleted.then_some(()).ok_or(Error::NotFound("code"))
    }
}

pub(crate) fn worth_keeping(found: Vec<FoundCode>) -> Vec<Code> {
    let mut seen = HashSet::new();
    let mut codes = Vec::new();
    for FoundCode { format, text } in found {
        let text = text.replace(char::is_control, " ").trim().to_owned();
        let is_kept = !text.is_empty()
            && text.chars().count() <= MAX_CODE_CHARS
            && find_secret(&text).is_none()
            && !gives_access(&text)
            && !PLACE_LABEL.is_match(&text);
        if is_kept && seen.insert(text.clone()) {
            codes.push(Code { id: CodeId::generate(), format, text });
        }
    }
    codes.truncate(MAX_CODES);
    codes
}

/// What a question may contain of a code.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CodePart {
    pub folded: String,
    /// As it is in the texts of records, if it is a word.
    pub word: String,
    /// Whether it can only mean a code. Others, such as a year, may be there by chance.
    pub is_clear: bool,
}

/// Numbers next to each other also count as one, because long ones are printed in groups.
pub fn code_parts(question: &str) -> Vec<CodePart> {
    let mut numbers = Vec::new();
    let mut group = String::new();
    for word in question.split_whitespace() {
        if has_digit(word) {
            group += word;
            numbers.push(word.to_owned());
        } else {
            numbers.push(std::mem::take(&mut group));
        }
    }
    numbers.push(group);

    let whole = fold(question);
    let words = key_words(question).into_iter().chain(numbers);
    let parts = words.filter_map(|word| {
        let folded = fold(&word);
        let length = folded.chars().count();
        let is_clear = has_digit(&word) && (length >= MIN_CLEAR_PART_CHARS || folded == whole);
        (length >= MIN_PART_CHARS).then_some(CodePart { folded, word, is_clear })
    });
    // The words come first, so that the same part is the word.
    let mut seen = HashSet::new();
    parts.filter(|part| seen.insert(part.folded.clone())).take(MAX_PARTS).collect()
}

fn has_digit(text: &str) -> bool {
    text.contains(|c: char| c.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_each_code_once_without_control_characters() {
        let label = format!("https://tesseract.example/places/{}", CodeId::generate());
        let long = "9".repeat(501);
        let found = ["SN 47\u{1d}11", "SN 47 11", "\0", &long, "WIFI:S:Home;P:abc;;", &label];
        let found = found.map(|text| FoundCode { format: "QR Code".into(), text: text.into() });
        let kept = worth_keeping(found.into());
        assert_eq!(Vec::from_iter(kept.iter().map(|code| &code.text)), ["SN 47 11"]);
    }

    fn parts(question: &str) -> Vec<(String, bool)> {
        code_parts(question).into_iter().map(|part| (part.folded, part.is_clear)).collect()
    }

    #[test]
    fn a_question_can_contain_a_code_in_groups() {
        let expected = ["001916", "002326", "8001916002326"].map(|part| (part.to_owned(), true));
        assert_eq!(parts("8 001916 002326"), expected);
        assert_eq!(parts("Where is AB-12/34?"), [("ab1234".to_owned(), true)]);
        assert!(parts("saw 12").is_empty());
    }

    #[test]
    fn a_short_number_means_a_code_only_by_itself() {
        assert_eq!(parts("47-11"), [("4711".to_owned(), true)]);
        assert!(parts("bills of 2025").contains(&("2025".to_owned(), false)));
        assert!(!parts("hammer")[0].1);
    }
}
