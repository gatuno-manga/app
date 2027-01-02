//! What a download was made with, kept with its record (#983).
//!
//! The cache of `content` holds one manifest per chapter and replaces it when the server answers
//! with other pages (a new scrape, a better version, repaired tall pages). The files on disk are
//! those of the plan, so the copy is opened with the content the plan had.

use gatuno_content::{
    Chapter, ChapterContent, ChapterKind, DocumentFormat, Manifest, PageImage, ScanGroup,
};

use crate::domain::file::{ByteCount, FileName, FileRecord};
use crate::domain::transfer::Source;

/// The content and the credits of a chapter as a plan saw them.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    /// What the chapter held.
    pub content: ChapterContent,
    /// Who it was credited to.
    pub scan_groups: Vec<ScanGroup>,
}

impl Snapshot {
    /// The snapshot of a manifest.
    #[must_use]
    pub fn of(manifest: &Manifest) -> Self {
        Self {
            content: manifest.content.clone(),
            scan_groups: manifest.scan_groups.clone(),
        }
    }

    /// The manifest the copy is opened with: what the chapter is called and what is next to it
    /// as `current` says now, what it holds and its kind as the copy has them.
    #[must_use]
    pub fn over(self, current: Manifest) -> Manifest {
        let kind = kind_of(&self.content, current.chapter.kind);
        Manifest {
            chapter: Chapter {
                kind,
                ..current.chapter
            },
            content: self.content,
            scan_groups: self.scan_groups,
        }
    }

    /// Whether `count` files are what this holds.
    #[must_use]
    pub const fn fits(&self, count: usize) -> bool {
        match &self.content {
            ChapterContent::Images { pages } => count == pages.len() && count > 0,
            ChapterContent::Document { .. } => count == 1,
            ChapterContent::Text { .. } => count == 0,
            ChapterContent::NotReady(_) => false,
        }
    }

    /// The address of the file at `position` of the plan.
    #[must_use]
    pub fn address(&self, position: usize) -> Option<&str> {
        match &self.content {
            ChapterContent::Images { pages } => pages.get(position).map(|page| page.url.as_str()),
            ChapterContent::Document { url, .. } => (position == 0).then_some(url.as_str()),
            ChapterContent::Text { .. } | ChapterContent::NotReady(_) => None,
        }
    }

    /// Whether the file at `position` was fetched from the path of `url`. An address that is not
    /// known is of no path.
    fn is_at(&self, position: usize, url: &str) -> bool {
        let address = self.address(position).filter(|known| !known.is_empty());
        address.map(path_of) == Some(path_of(url))
    }

    /// The snapshot of a download finished before snapshots were kept. The stored manifest is
    /// it when it agrees with the files, without its addresses unless the size of every file says
    /// they are of these files and not of others that replaced them. When it does not agree, the server replaced the chapter since,
    /// and the files, which are whole, are described by themselves: pages with no metadata, or
    /// the document. `None` when neither can be said, as for a text chapter whose text is gone.
    #[must_use]
    pub fn of_files(stored: &Manifest, files: &[FileRecord]) -> Option<Self> {
        let cached = Some(Self::of(stored)).filter(|each| each.agrees(files));
        let cached = cached.map(|each| addressed(each, files));
        cached.or_else(|| described(files).map(Self::uncredited))
    }

    /// Whether every file has the size the content states for it.
    fn is_proven_by(&self, files: &[FileRecord]) -> bool {
        match &self.content {
            ChapterContent::Images { pages } => pages.iter().zip(files).all(proven_page),
            ChapterContent::Document { size_bytes, .. } => proven(*size_bytes, files.first()),
            ChapterContent::Text { .. } | ChapterContent::NotReady(_) => true,
        }
    }

    fn forget_addresses(&mut self) {
        match &mut self.content {
            ChapterContent::Images { pages } => pages.iter_mut().for_each(|page| page.url.clear()),
            ChapterContent::Document { url, .. } => url.clear(),
            ChapterContent::Text { .. } | ChapterContent::NotReady(_) => (),
        }
    }

    /// A content nobody is credited for: the credits of the stored manifest are of other pages.
    const fn uncredited(content: ChapterContent) -> Self {
        Self {
            content,
            scan_groups: Vec::new(),
        }
    }

    /// Whether the files can be the ones of this content: as many, no size it states other than
    /// the one of the file, and a document of the same format.
    fn agrees(&self, files: &[FileRecord]) -> bool {
        let sized = match &self.content {
            ChapterContent::Images { pages } => pages.iter().zip(files).all(same_size),
            ChapterContent::Document {
                format, size_bytes, ..
            } => all_of(*format, files) && files.iter().all(|file| of_size(*size_bytes, file)),
            ChapterContent::Text { .. } | ChapterContent::NotReady(_) => true,
        };
        self.fits(files.len()) && sized
    }
}

/// `snapshot`, with no address when a file could be another than the one at its address.
fn addressed(mut snapshot: Snapshot, files: &[FileRecord]) -> Snapshot {
    if !snapshot.is_proven_by(files) {
        snapshot.forget_addresses();
    }
    snapshot
}

fn all_of(format: DocumentFormat, files: &[FileRecord]) -> bool {
    files
        .iter()
        .all(|file| format_of(&file.name) == Some(format))
}

fn stated_size(page: &PageImage) -> Option<u64> {
    page.metadata.as_ref().and_then(|each| each.size_bytes)
}

/// Whether `file` is not of another size than the one stated.
fn of_size(stated: Option<u64>, file: &FileRecord) -> bool {
    stated.is_none_or(|size| file.length.is_some_and(|length| length.get() == size))
}

fn same_size((page, file): (&PageImage, &FileRecord)) -> bool {
    of_size(stated_size(page), file)
}

/// Whether a size is stated and `file` has it.
fn proven(stated: Option<u64>, file: Option<&FileRecord>) -> bool {
    let length = file.and_then(|each| each.length);
    stated.is_some() && stated == length.map(ByteCount::get)
}

fn proven_page((page, file): (&PageImage, &FileRecord)) -> bool {
    proven(stated_size(page), Some(file))
}

const fn kind_of(content: &ChapterContent, otherwise: ChapterKind) -> ChapterKind {
    match content {
        ChapterContent::Images { .. } => ChapterKind::Image,
        ChapterContent::Document { .. } => ChapterKind::Document,
        ChapterContent::Text { .. } => ChapterKind::Text,
        ChapterContent::NotReady(_) => otherwise,
    }
}

fn format_of(name: &FileName) -> Option<DocumentFormat> {
    let (_, extension) = name.as_str().rsplit_once('.')?;
    DocumentFormat::from_name(extension)
}

/// What the names of the files say they are.
fn described(files: &[FileRecord]) -> Option<ChapterContent> {
    let first = files.first()?;
    if first.name.as_str().starts_with("pages/") {
        let page = |index| PageImage {
            index,
            url: String::new(),
            metadata: None,
        };
        let count = u32::try_from(files.len()).ok()?;
        return Some(ChapterContent::Images {
            pages: (0..count).map(page).collect(),
        });
    }
    Some(ChapterContent::Document {
        format: format_of(&first.name)?,
        url: String::new(),
        size_bytes: first.length.map(ByteCount::get),
    })
}

/// The plan of a chapter: its files and what they were made from.
#[derive(Debug, Clone, PartialEq)]
pub struct Planned {
    /// The files to fetch.
    pub sources: Vec<Source>,
    /// What to keep for the reader; `None` from a source of manifests that has none.
    pub snapshot: Option<Snapshot>,
}

impl From<Vec<Source>> for Planned {
    fn from(sources: Vec<Source>) -> Self {
        Self {
            sources,
            snapshot: None,
        }
    }
}

/// A record that holds files of the chapter being planned, with what they were made from.
#[derive(Debug)]
pub struct Holder {
    /// Its files.
    pub files: Vec<FileRecord>,
    /// Its snapshot; none for a download from before they were kept.
    pub snapshot: Option<Snapshot>,
}

impl Holder {
    /// Its files, with no length for one that `sources`, a new plan of the same record, does not
    /// have from the same path under the same name, which says the place in the chapter
    /// (`DOWN-C23`). With no snapshot the path of no file is known, so none keeps its length.
    #[must_use]
    pub fn unreplaced(&self, sources: &[Source]) -> Vec<FileRecord> {
        let placed = self.files.iter().enumerate();
        let checked = placed.map(|(position, file)| FileRecord {
            length: file
                .length
                .filter(|_| self.stays((position, file), sources)),
            ..file.clone()
        });
        checked.collect()
    }

    fn stays(&self, (position, file): (usize, &FileRecord), sources: &[Source]) -> bool {
        let source = sources.iter().find(|source| source.name == file.name);
        let known = source.filter(|_| self.snapshot.is_some());
        known.is_some_and(|source| self.is_same((position, file), source))
    }

    /// Whether it has a finished file under `name` that is not what `source` would put there.
    fn would_lose(&self, name: &FileName, source: &Source) -> bool {
        let mut finished = self.files.iter().enumerate();
        let found = finished.find(|(_, file)| file.name == *name && file.length.is_some());
        found.is_some_and(|placed| !self.is_same(placed, source))
    }

    /// The same file by the path of its address, which a signed one keeps, and by the size the
    /// manifest states. With no snapshot only a stated size can say so.
    fn is_same(&self, (position, file): (usize, &FileRecord), source: &Source) -> bool {
        let sized = source.size.map(|size| file.length == Some(size));
        self.snapshot.as_ref().map_or_else(
            || sized.unwrap_or(false),
            |kept| kept.is_at(position, &source.url) && sized.unwrap_or(true),
        )
    }
}

/// The path of an address, without the host, the query and the fragment.
#[must_use]
pub fn path_of(address: &str) -> &str {
    let bare = address.split(['?', '#']).next().unwrap_or_default();
    match bare.split_once("://") {
        Some((_, rest)) => rest
            .find('/')
            .and_then(|start| rest.get(start..))
            .unwrap_or_default(),
        None => bare,
    }
}

/// The folder the files of a record are in: 1 for the root of the chapter, and for a record with
/// no file.
#[must_use]
pub fn folder_of(files: &[FileRecord]) -> usize {
    let first = files
        .first()
        .and_then(|file| file.name.as_str().split_once('/'));
    let number = first.and_then(|(head, _)| head.strip_prefix('v')?.parse().ok());
    number.unwrap_or(1)
}

/// `sources` under names no other record would lose a file to.
///
/// The files of a chapter are shared by the records of every owner (#765), so a download of
/// another version of it goes into a folder of its own (`v2/`, `v3/`, ...). The names stay as
/// they are when nothing differs. The folder `own`, where the record being planned has its files,
/// is tried first, so that what it finished is kept.
#[must_use]
pub fn apart(sources: Vec<Source>, own: usize, holders: &[Holder]) -> Vec<Source> {
    // Each holder keeps its files in one folder, so one of these is free.
    let folders = std::iter::once(own).chain(1..=holders.len().saturating_add(1));
    let free = |folder: usize| clear_in(folder, (&sources, holders));
    folders.into_iter().find_map(free).unwrap_or(sources)
}

/// The sources moved to `folder`, when no holder loses a file there.
fn clear_in(folder: usize, (sources, holders): (&[Source], &[Holder])) -> Option<Vec<Source>> {
    let placed = sources.iter().map(|source| under(folder, source));
    let placed = placed.collect::<Option<Vec<_>>>()?;
    let lost = |source: &Source| {
        let mut holders = holders.iter();
        holders.any(|holder| holder.would_lose(&source.name, source))
    };
    (!placed.iter().any(lost)).then_some(placed)
}

fn under(folder: usize, source: &Source) -> Option<Source> {
    let name = match folder {
        1 => source.name.clone(),
        _ => FileName::new(&format!("v{folder}/{}", source.name.as_str())).ok()?,
    };
    Some(Source {
        name,
        ..source.clone()
    })
}

#[cfg(test)]
mod tests {
    use gatuno_content::{
        Chapter, ChapterContent, ChapterKind, DocumentFormat, Manifest, PageImage, ServerRead,
    };
    use gatuno_core::{BookId, ChapterId};

    use crate::domain::file::{ByteCount, FileName, FileRecord};
    use crate::domain::snapshot::{Holder, Snapshot, apart, folder_of, path_of};
    use crate::domain::transfer::Source;

    const NAME: &str = "pages/0001.webp";

    fn source(url: &str, size: Option<u64>) -> Source {
        Source {
            name: FileName::new(NAME).expect("name"),
            url: url.to_owned(),
            size: size.map(ByteCount::new),
        }
    }

    /// A record with the three bytes of `url` under `name`.
    fn holder(name: &str, url: Option<&str>) -> Holder {
        let page = |url: &str| Snapshot {
            content: ChapterContent::Images {
                pages: vec![PageImage {
                    index: 0,
                    url: url.to_owned(),
                    metadata: None,
                }],
            },
            scan_groups: Vec::new(),
        };
        Holder {
            files: vec![FileRecord {
                name: FileName::new(name).expect("name"),
                length: Some(ByteCount::new(3)),
            }],
            snapshot: url.map(page),
        }
    }

    fn placed(new: Source, holders: &[Holder]) -> String {
        let placed = apart(vec![new], 1, holders);
        placed[0].name.as_str().to_owned()
    }

    #[test]
    fn only_another_file_under_a_finished_name_moves_the_plan() {
        let old = holder(NAME, Some("https://a.example/s3/old.webp?sig=1"));
        let same = source("http://b.example/s3/old.webp?sig=2", None);
        assert_eq!(placed(same, std::slice::from_ref(&old)), NAME);
        let another = source("https://a.example/s3/new.webp", Some(3));
        assert_eq!(
            placed(another, std::slice::from_ref(&old)),
            "v2/pages/0001.webp"
        );
        let resized = source("https://a.example/s3/old.webp", Some(4));
        assert_eq!(
            placed(resized, std::slice::from_ref(&old)),
            "v2/pages/0001.webp"
        );
    }

    fn kept_lengths(record: &Holder, source: Source) -> bool {
        record.unreplaced(&[source])[0].length.is_some()
    }

    #[test]
    fn a_file_keeps_its_length_only_under_the_path_it_was_fetched_from() {
        let old = holder(NAME, Some("https://a.example/s3/old.webp?sig=1"));
        let same = source("http://b.example/s3/old.webp?sig=2#x", None);
        assert!(kept_lengths(&old, same));
        assert!(!kept_lengths(&old, source("/s3/new.webp", Some(3))));
        assert!(!kept_lengths(&old, source("/s3/old.webp", Some(4))));
        assert!(!kept_lengths(
            &holder(NAME, None),
            source("/s3/old.webp", Some(3))
        ));
        let named = Source {
            name: FileName::new("pages/0002.webp").expect("name"),
            ..source("/s3/old.webp", None)
        };
        assert!(!kept_lengths(&old, named));
    }

    #[test]
    fn a_replaced_document_loses_its_length() {
        let old = Holder {
            files: vec![FileRecord {
                name: FileName::new("document.pdf").expect("name"),
                length: Some(ByteCount::new(3)),
            }],
            snapshot: Some(Snapshot::of(&stored(document(DocumentFormat::Pdf, None)))),
        };
        let listed = |url: &str| Source {
            name: FileName::new("document.pdf").expect("name"),
            ..source(url, None)
        };
        assert!(kept_lengths(&old, listed("/s3/new?sig=1")));
        assert!(!kept_lengths(&old, listed("/s3/newer")));
    }

    #[test]
    fn a_third_version_has_a_third_folder() {
        let holders = [
            holder(NAME, Some("/s3/old.webp")),
            holder("v2/pages/0001.webp", Some("/s3/new.webp")),
        ];
        assert_eq!(
            placed(source("/s3/newer.webp", None), &holders),
            "v3/pages/0001.webp"
        );
        assert_eq!(
            placed(source("/s3/new.webp", None), &holders),
            "v2/pages/0001.webp"
        );
    }

    #[test]
    fn a_record_with_no_snapshot_keeps_its_name_only_for_a_stated_size_that_matches() {
        let old = [holder(NAME, None)];
        assert_eq!(placed(source("/s3/p.webp", Some(3)), &old), NAME);
        assert_eq!(
            placed(source("/s3/p.webp", None), &old),
            "v2/pages/0001.webp"
        );
    }

    fn stored(content: ChapterContent) -> Manifest {
        Manifest {
            chapter: Chapter {
                chapter_id: ChapterId::new("c0000000-0000-4000-8000-000000000001").expect("id"),
                book_id: BookId::new("b0000000-0000-4000-8000-000000000001").expect("id"),
                title: None,
                index: 1.0,
                language_code: "en".to_owned(),
                kind: ChapterKind::Document,
                status: None,
                neighbours: None,
                server_read: ServerRead::Unknown,
            },
            content,
            scan_groups: Vec::new(),
        }
    }

    fn document(format: DocumentFormat, size_bytes: Option<u64>) -> ChapterContent {
        ChapterContent::Document {
            format,
            url: "/s3/new".to_owned(),
            size_bytes,
        }
    }

    fn adopted(content: ChapterContent) -> ChapterContent {
        let files = [FileRecord {
            name: FileName::new("document.pdf").expect("name"),
            length: Some(ByteCount::new(3)),
        }];
        let made = Snapshot::of_files(&stored(content), &files);
        made.expect("a snapshot").content
    }

    #[test]
    fn a_stored_document_of_another_format_is_not_adopted() {
        let found = adopted(document(DocumentFormat::Epub, None));
        assert_eq!(described_as(found), (DocumentFormat::Pdf, String::new()));
    }

    fn described_as(content: ChapterContent) -> (DocumentFormat, String) {
        match content {
            ChapterContent::Document { format, url, .. } => (format, url),
            other => panic!("not a document: {other:?}"),
        }
    }

    #[test]
    fn a_stored_document_has_its_address_only_when_its_size_proves_it() {
        let address = |size| described_as(adopted(document(DocumentFormat::Pdf, size))).1;
        assert_eq!(address(Some(3)), "/s3/new");
        assert_eq!(address(None), "");
        assert_eq!(address(Some(4)), "");
    }

    #[test]
    fn the_own_folder_of_a_record_is_the_one_of_its_files() {
        let file = |name: &str| FileRecord {
            name: FileName::new(name).expect("name"),
            length: None,
        };
        assert_eq!(folder_of(&[]), 1);
        assert_eq!(folder_of(&[file("pages/0001.webp")]), 1);
        assert_eq!(folder_of(&[file("v3/pages/0001.webp")]), 3);
        let placed = apart(vec![source("/s3/p.webp", None)], 2, &[]);
        assert_eq!(placed[0].name.as_str(), "v2/pages/0001.webp");
    }

    #[test]
    fn the_path_of_an_address_has_no_host_query_or_fragment() {
        assert_eq!(path_of("https://a.example/s3/p.webp?sig=1#x"), "/s3/p.webp");
        assert_eq!(path_of("http://b.example:3000/s3/p.webp"), "/s3/p.webp");
        assert_eq!(path_of("/s3/p.webp?sig=2"), "/s3/p.webp");
        assert_eq!(path_of("https://a.example"), "");
    }
}
