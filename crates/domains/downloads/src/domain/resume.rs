//! Going on with a file whose transfer was cut off (`DOWN-G2`, #897): which version of the file the
//! bytes on disk are of, and when an answer of the server continues them.
//!
//! The bytes of two versions are never put together. The rest of a file is asked for with the
//! validator of the answer that gave the first bytes (`If-Range`), and the answer is used only when
//! it repeats that validator, starts where the bytes on disk end and names the same total: a
//! storage that ignores `If-Range` answers with the range of whatever it has now (`RustFS` did until
//! 1.1.0). Anything else means the whole file again.

use std::time::SystemTime;

use crate::domain::file::{ByteCount, FileName};
use crate::domain::transfer::Source;

/// The size from which a file is worth going on with: 1 MiB.
///
/// Below it a file starts again. A page image is a few hundred kilobytes, which take about as long
/// as the request for the rest of them; at 1 Mbit/s a file of this size takes eight seconds, so no
/// run is too short for it. A smaller file costs no write besides its own. It is also what a try
/// must bring for the tries to be counted anew.
pub const RESUMABLE: ByteCount = ByteCount::new(1024 * 1024);

/// What names one version of a file at its address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Validator {
    /// A strong `ETag`.
    Tag(String),
    /// A `Last-Modified` that is older than the answer, so no second version has the same one.
    Date(String),
}

/// The `Last-Modified` of an answer.
#[derive(Debug, Clone, Copy)]
pub struct Modified<'head> {
    /// The header, as it came.
    pub text: &'head str,
    /// The moment it names.
    pub moment: SystemTime,
    /// The `Date` of the answer.
    pub answered: SystemTime,
}

impl Validator {
    /// The validator of an answer with these headers. A weak `ETag` names no exact bytes, and with
    /// one the date may not be used either (RFC 9110, 13.1.5).
    #[must_use]
    pub fn of(tag: Option<&str>, modified: Option<&Modified<'_>>) -> Option<Self> {
        let older = modified.filter(|each| each.moment < each.answered);
        let dated = || older.map(|each| Self::Date(each.text.to_owned()));
        tag.map_or_else(dated, Self::strong)
    }

    fn strong(tag: &str) -> Option<Self> {
        is_strong(tag).then(|| Self::Tag(tag.to_owned()))
    }

    /// The text for `If-Range`.
    #[must_use]
    pub fn as_text(&self) -> &str {
        match self {
            Self::Tag(text) | Self::Date(text) => text,
        }
    }
}

fn is_strong(tag: &str) -> bool {
    tag.len() > 2 && tag.starts_with('"') && tag.ends_with('"')
}

/// The part of a file a `Content-Range` names: `bytes first-last/total`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    /// The first byte.
    pub first: u64,
    /// The last byte.
    pub last: u64,
    /// The length of the whole file.
    pub total: u64,
}

impl Span {
    /// Reads the header; `None` for another unit, an unknown total or anything malformed.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let (range, total) = text.trim().strip_prefix("bytes ")?.split_once('/')?;
        let (first, last) = range.split_once('-')?;
        Some(Self {
            first: first.trim().parse().ok()?,
            last: last.trim().parse().ok()?,
            total: total.trim().parse().ok()?,
        })
    }
}

/// How much of the file an answer holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Portion {
    /// All of it (200).
    Whole,
    /// A part (206).
    Span(Span),
    /// A part that does not say which.
    Unknown,
}

/// Whether the bytes of an answer are the file, or another form of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Coding {
    /// They are the file.
    Identity,
    /// They are compressed (`Content-Encoding`): a range counts the bytes of that form.
    Encoded,
}

/// The head of an answer to a request for a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Head {
    /// The `Content-Length`, when it has one: the length of this answer.
    pub declared: Option<ByteCount>,
    /// How much of the file it is.
    pub portion: Portion,
    /// The version it is of, when it says so.
    pub validator: Option<Validator>,
    /// The form of its bytes.
    pub coding: Coding,
    /// The `Content-Type`, when it has one.
    pub media: Option<String>,
}

/// A version of a file of a chapter: bytes with the same one may be put together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    /// The final name of the file.
    pub name: FileName,
    /// The address it came from.
    pub url: String,
    /// What names the version there.
    pub validator: Validator,
    /// The length of the whole file.
    pub total: ByteCount,
}

impl Version {
    /// The version of a whole answer, when a cut can go on from its bytes: it is
    /// [`RESUMABLE`], has the size the manifest states, is not compressed and has a validator.
    #[must_use]
    pub fn of(source: &Source, head: &Head) -> Option<Self> {
        let total = head.declared.filter(|total| *total >= RESUMABLE)?;
        let plain = head.portion == Portion::Whole && head.coding == Coding::Identity;
        let version = Self {
            name: source.name.clone(),
            url: source.url.clone(),
            validator: head.validator.clone()?,
            total,
        };
        (plain && version.is_of(source)).then_some(version)
    }

    /// Whether it is a version of the file the manifest names now: under the same name and
    /// address, with the size it states. A chapter replaced on the server has other addresses.
    #[must_use]
    pub fn is_of(&self, source: &Source) -> bool {
        let sized = source.size.is_none_or(|size| size == self.total);
        self.name == source.name && self.url == source.url && sized
    }
}

/// The bytes on disk of a file whose transfer was cut off.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saved {
    /// The version they are of.
    pub version: Version,
    /// How many, from the first one: more than none and fewer than the total.
    pub length: ByteCount,
}

/// What to do with an answer to a request for the rest of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reply {
    /// It goes on from the saved bytes.
    Rest,
    /// It is the whole file: written from the start.
    Whole,
    /// It is neither: the whole file has to be asked for.
    Other,
}

impl Saved {
    /// What `head`, the answer to a request for the rest, is.
    #[must_use]
    pub fn judge(&self, head: &Head) -> Reply {
        match head.portion {
            Portion::Whole => Reply::Whole,
            Portion::Span(span) if self.is_rest(span, head) => Reply::Rest,
            Portion::Span(_) | Portion::Unknown => Reply::Other,
        }
    }

    /// Whether `head`, of a whole answer, names another version of the file: the saved bytes are of no
    /// use then. An answer that names none says nothing of them.
    #[must_use]
    pub fn is_outdated_by(&self, head: &Head) -> bool {
        let named = head.validator.as_ref().zip(head.declared);
        let own = (&self.version.validator, self.version.total);
        head.coding == Coding::Identity && named.is_some_and(|named| named != own)
    }

    fn is_rest(&self, span: Span, head: &Head) -> bool {
        let total = self.version.total.get();
        let asked = Span {
            first: self.length.get(),
            last: total.saturating_sub(1),
            total,
        };
        let rest = total.saturating_sub(self.length.get());
        let sized = head.declared.is_none_or(|length| length.get() == rest);
        let same = head.validator.as_ref() == Some(&self.version.validator);
        span == asked && sized && same && head.coding == Coding::Identity
    }
}
