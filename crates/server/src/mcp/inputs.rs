//! What apps call the tools with.

use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Deserialize, JsonSchema)]
pub struct Question {
    /// In plain words, in the language of the person. If nothing fits, try another language that
    /// they may have used
    pub question: String,
    /// 5 if left out, at most 20
    pub limit: Option<u32>,
    /// Only search in this one. All of them if left out
    pub workspace: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
pub struct NewNote {
    /// In the person's own words, and understandable without the conversation. Text and context
    /// may have 6,000 characters together
    pub text: String,
    /// Extra words that help to find the note, such as what a tool is used for
    pub context: Option<String>,
    /// Only if the person says where to save it. Others may see what is in a workspace
    pub workspace: Option<String>,
    /// Leave this out at first. True only if the answer was that similar notes exist, and none of
    /// them is about the same thing
    pub even_if_similar: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
pub struct ChangedText {
    /// The id of the note or item in the search results
    #[schemars(with = "String")]
    pub id: Uuid,
    /// The whole text with the change in it, or the name of an item. Unchanged if left out
    pub text: Option<String>,
    /// The whole new context. Unchanged if left out, and removed if empty
    pub context: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
pub struct ItemName {
    /// What it is, with details such as brand, size or colour
    pub name: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct NewItem {
    /// What it is, with details that tell it apart, such as brand, size or colour
    pub name: String,
    /// What it is used for, and other words that someone might search for
    pub context: Option<String>,
    /// How many there are in each place
    pub stock: Vec<Count>,
    /// Only if the person says where to save it. Others may see what is in a workspace
    pub workspace: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
pub struct ChangedStock {
    /// The id of the item in the search results
    #[schemars(with = "String")]
    pub item_id: Uuid,
    /// How many there are in each place now. Replaces everything that was there before
    pub stock: Vec<Count>,
}

#[derive(Deserialize, JsonSchema)]
pub struct WantedPhoto {
    /// The id of the note or item in the search results
    #[schemars(with = "String")]
    pub id: Uuid,
    /// 1 for the first photo, which is shown if this is left out
    pub number: Option<u32>,
}

#[derive(Deserialize, JsonSchema)]
pub struct Chosen {
    /// The id of the note or item
    #[schemars(with = "String")]
    pub id: Uuid,
}

#[derive(Deserialize, JsonSchema)]
pub struct DeletedPage {
    /// Only what was deleted before this. To get the next ones, use the deleted_at of the last one
    /// in the previous answer
    #[serde(default, with = "time::serde::rfc3339::option")]
    #[schemars(with = "Option<String>")]
    pub deleted_before: Option<OffsetDateTime>,
}

#[derive(Deserialize, JsonSchema)]
pub struct ChosenVersion {
    /// The id of the note or item
    #[schemars(with = "String")]
    pub id: Uuid,
    /// The version_id in the answer of list_versions
    #[schemars(with = "String")]
    pub version_id: Uuid,
}

#[derive(Deserialize, JsonSchema)]
pub struct Move {
    /// The id of the note or item in the search results
    #[schemars(with = "String")]
    pub id: Uuid,
    /// The name of the workspace it moves to
    pub workspace: String,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(inline)]
pub struct Count {
    /// 0 if there are none left
    pub count: u32,
    /// From the outermost place to the innermost, such as ["Home", "Storage room", "First
    /// shelf"]. Empty if it is unknown
    pub place: Vec<String>,
}
