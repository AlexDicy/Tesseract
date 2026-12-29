use std::fmt;

use time::OffsetDateTime;
use uuid::Uuid;

macro_rules! id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(pub Uuid);

        impl $name {
            pub fn generate() -> Self {
                Self(Uuid::now_v7())
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }

        impl std::str::FromStr for $name {
            type Err = uuid::Error;

            fn from_str(text: &str) -> std::result::Result<Self, Self::Err> {
                text.parse().map(Self)
            }
        }
    };
}

id!(UserId);
id!(WorkspaceId);
id!(RecordId);
id!(SignInId);
id!(SessionId);
id!(AccessTokenId);
id!(PlaceId);
id!(PhotoId);
id!(CodeId);
id!(VersionId);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct User {
    pub id: UserId,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Workspace {
    pub id: WorkspaceId,
    pub name: String,
}

/// Each role includes the ones before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    Reader,
    Editor,
    Owner,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Membership {
    pub workspace: Workspace,
    pub role: Role,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    pub user: User,
    pub role: Role,
}

/// A note, or an item if it has stock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub id: RecordId,
    pub workspace: WorkspaceId,
    pub text: String,
    /// Extra words that help to find the record, such as what a tool is used for.
    pub context: Option<String>,
    pub stock: Vec<Stock>,
    pub photos: Vec<PhotoId>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

impl Record {
    pub fn position(&self) -> RecordPosition {
        RecordPosition { time: self.created_at, id: self.id }
    }
}

/// How many of an item are in one place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stock {
    pub count: u32,
    /// Nothing if it is unknown.
    pub place: Option<PlaceId>,
}

/// What a record said before it was changed. Search never finds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    pub id: VersionId,
    pub text: String,
    pub context: Option<String>,
    pub stock: Vec<PastStock>,
    /// When the record was saved like this.
    pub saved_at: OffsetDateTime,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PastStock {
    pub count: u32,
    /// Nothing if it was unknown.
    pub place: Option<PastPlace>,
}

/// Has the names of that time, because the place may be removed later, or the record moved to
/// another workspace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PastPlace {
    pub id: PlaceId,
    /// From the outermost place to this one.
    pub path: Vec<String>,
}

/// Where a record is in the list of all records, or of the deleted ones. Stays valid when the
/// record leaves the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordPosition {
    /// When the record was created or deleted.
    pub time: OffsetDateTime,
    pub id: RecordId,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Draft {
    pub text: String,
    pub context: Option<String>,
    pub stock: Vec<Stock>,
    pub photos: Vec<PhotoId>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SearchHit {
    pub record: Record,
    /// Orders the hits of one search. [`Tesseract::count_close`] says which are worth showing.
    ///
    /// [`Tesseract::count_close`]: crate::Tesseract::count_close
    pub score: f32,
}
