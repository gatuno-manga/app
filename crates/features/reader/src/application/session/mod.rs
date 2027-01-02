//! One opened chapter: its source and its pages.
//!
//! The functions that branch are free functions or flat methods: the lints of the workspace
//! allow two levels of nesting, and a method of an `impl` already is one.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gatuno_content::{ChapterContent, ContentError, Loaded as Fetched, Manifest, Origin};
use gatuno_core::{Ask, ChapterId, ErrorCode};
use tokio::sync::watch;

use crate::domain::{
    ChapterManifests, ChapterName, DocumentFiles, DocumentRequest, DownloadedChapter,
    DownloadedChapters, Held, ImageAddresses, ImageSource, Links, Loaded, Neighbours, NotReady,
    Pace, PageError, PageFailure, PageFiles, PageRequest, ProgressLog, Reach, ServerReach, Source,
    StartAt, TextParsing,
};

mod document;
mod image;

/// What a session is built over.
#[derive(Debug, Clone)]
pub struct Ports {
    /// The downloaded copies.
    pub downloads: Arc<dyn DownloadedChapters>,
    /// The manifests of `content`.
    pub manifests: Arc<dyn ChapterManifests>,
    /// The page cache.
    pub pages: Arc<dyn PageFiles>,
    /// Where the images of a text chapter are.
    pub images: Arc<dyn ImageAddresses>,
    /// The document cache.
    pub documents: Arc<dyn DocumentFiles>,
    /// The parser of the text of a text chapter.
    pub texts: Arc<dyn TextParsing>,
    /// The reports of what is read, and the kept page (`progress`).
    pub progress: Arc<dyn ProgressLog>,
    /// Whether the server answers.
    pub server: Arc<dyn ServerReach>,
}

/// Why a chapter did not open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unopened {
    /// The server has not finished the chapter.
    NotReady(NotReady),
    /// The server does not answer and nothing on this device opens it (`READ-O2`).
    Offline,
    /// It failed with a shared code.
    Failed(ErrorCode),
}

/// Where the pages are, now.
#[derive(Debug)]
enum Plan {
    /// The file of every page, in order.
    Downloaded(Vec<PathBuf>),
    /// The URL of every page, in order.
    Online(Vec<String>),
}

/// What was served for a page, so a report about it needs no path from the caller.
#[derive(Debug, Clone)]
struct Served {
    request: PageRequest,
    file: PathBuf,
}

/// One opened chapter, created per open and dropped with it (`READ-R3`).
///
/// A downloaded chapter is read from disk; the first page whose file is gone makes the session
/// open the download again, which reports it broken and pauses it, and from then on the session
/// reads online. Online, a page is fetched into the page cache, and a file missing when it is
/// answered is fetched once more and then fails (decision 47).
#[derive(Debug)]
pub struct Session {
    ports: Ports,
    chapter: ChapterId,
    loaded: Loaded,
    links: Links,
    source: watch::Sender<Source>,
    plan: Mutex<Arc<Plan>>,
    served: Mutex<HashMap<u32, Served>>,
    /// The references of the images the text shows.
    images: HashSet<ImageSource>,
    /// What the page cache served for the images of a text chapter.
    shown: Mutex<HashMap<ImageSource, Served>>,
    /// What the document cache served, so the report of a missing file needs no path.
    document: Mutex<Option<DocumentRequest>>,
}

impl Session {
    /// Opens `chapter`: the downloaded copy when there is a whole one, else the manifest from
    /// `content` (`READ-O1`). `opening` says at which page.
    ///
    /// # Errors
    ///
    /// [`Unopened`] says why there is no session.
    pub async fn open(
        ports: Ports,
        chapter: &ChapterId,
        opening: StartAt,
    ) -> Result<Self, Unopened> {
        match ports.downloads.open(chapter).await {
            Some(found) => Self::downloaded(ports, &found, opening).await,
            None => online(ports, chapter, opening).await,
        }
    }

    async fn downloaded(
        ports: Ports,
        found: &DownloadedChapter,
        opening: StartAt,
    ) -> Result<Self, Unopened> {
        let opened = (Source::Downloaded, opening);
        let loaded = loaded_of(&ports.texts, &found.manifest, opened).await?;
        let loaded = titled(&ports, loaded).await;
        let links = Links::of(&found.manifest);
        Ok(Self::new(
            ports,
            (loaded, links),
            Plan::Downloaded(found.files.clone()),
        ))
    }

    fn new(ports: Ports, (mut loaded, links): (Loaded, Links), plan: Plan) -> Self {
        loaded.neighbours = neighbours_of(&ports, &links);
        Self {
            ports,
            chapter: loaded.chapter_id.clone(),
            source: watch::Sender::new(loaded.source),
            images: image::shown_by(&loaded.body),
            loaded,
            links,
            plan: Mutex::new(Arc::new(plan)),
            served: Mutex::default(),
            shown: Mutex::default(),
            document: Mutex::default(),
        }
    }

    /// The links the chapter opened with, which the screen refreshes from the server for a
    /// downloaded chapter (`READ-C28`).
    #[must_use]
    pub const fn links(&self) -> &Links {
        &self.links
    }

    /// Where the pages come from now, and a change when a broken download moves the session
    /// online.
    #[must_use]
    pub fn watch_source(&self) -> watch::Receiver<Source> {
        self.source.subscribe()
    }

    /// The chapter as the screen draws it.
    #[must_use]
    pub const fn loaded(&self) -> &Loaded {
        &self.loaded
    }

    /// The file of page `position`. The path is for the image pipeline of Rust.
    ///
    /// # Errors
    ///
    /// [`PageError`] says why there is none.
    pub async fn page(&self, position: u32) -> Result<PathBuf, PageError> {
        let plan = self.plan();
        match &*plan {
            Plan::Downloaded(files) => self.downloaded_page(position, files).await,
            Plan::Online(urls) => self.online_page(position, urls).await,
        }
    }

    /// Waits until page `position`, which just failed, may be asked for again. False at once for
    /// a downloaded page, a position the chapter does not have, and a failure that was an answer.
    pub async fn may_ask_again(&self, position: u32) -> bool {
        page_again(&self.ports, &self.plan(), position).await
    }

    fn plan(&self) -> Arc<Plan> {
        Arc::clone(&locked(&self.plan))
    }

    fn replace(&self, plan: Plan) {
        let source = match plan {
            Plan::Downloaded(_) => Source::Downloaded,
            Plan::Online(_) => Source::Online,
        };
        *locked(&self.plan) = Arc::new(plan);
        self.source.send_replace(source);
    }

    async fn downloaded_page(
        &self,
        position: u32,
        files: &[PathBuf],
    ) -> Result<PathBuf, PageError> {
        let file = files.get(index_of(position)).ok_or(PageError::OutOfRange)?;
        match self.ports.pages.present(file).then(|| file.clone()) {
            Some(found) => Ok(found),
            None => self.lost(position).await,
        }
    }

    /// A file of the download is gone: the download is opened again, which pauses it when it is
    /// broken, and the page is read from what is left.
    async fn lost(&self, position: u32) -> Result<PathBuf, PageError> {
        self.reopen().await;
        let plan = self.plan();
        match &*plan {
            Plan::Downloaded(files) => self.again(position, files),
            Plan::Online(urls) => self.online_page(position, urls).await,
        }
    }

    fn again(&self, position: u32, files: &[PathBuf]) -> Result<PathBuf, PageError> {
        let file = files.get(index_of(position)).ok_or(PageError::OutOfRange)?;
        let present = self.ports.pages.present(file);
        present.then(|| file.clone()).ok_or(PageError::Miss)
    }

    /// Opens the download again. A broken one comes back as none and is paused, so the session
    /// goes online from now on.
    async fn reopen(&self) {
        match self.ports.downloads.open(&self.chapter).await {
            Some(found) => self.replace(Plan::Downloaded(found.files)),
            None => self.go_online().await,
        }
    }

    /// The plan changes here, and the source with it.
    async fn go_online(&self) {
        match self
            .ports
            .manifests
            .manifest(&self.chapter, Ask::Saved)
            .await
        {
            Ok(found) => self.replace(Plan::Online(urls_of(&found.value.content))),
            Err(error) => no_manifest(error),
        }
    }

    async fn online_page(&self, position: u32, urls: &[String]) -> Result<PathBuf, PageError> {
        let url = urls.get(index_of(position)).ok_or(PageError::OutOfRange)?;
        let request = request_of(url);
        let file = self.fetched(&request).await?;
        let served = Served {
            request,
            file: file.clone(),
        };
        self.remember(position, served);
        Ok(file)
    }

    fn remember(&self, position: u32, served: Served) {
        locked(&self.served).insert(position, served);
    }

    /// The file of a page: a file that is gone when it is answered is a miss, fetched again
    /// once; a second one fails. A typed failure is never asked again.
    async fn fetched(&self, request: &PageRequest) -> Result<PathBuf, PageError> {
        let first = self.ports.pages.fetch(request).await.map_err(refused)?;
        match self.ports.pages.present(&first).then_some(first) {
            Some(file) => Ok(file),
            None => self.refetched(request).await,
        }
    }

    async fn refetched(&self, request: &PageRequest) -> Result<PathBuf, PageError> {
        self.ports.pages.missing(request);
        let second = self.ports.pages.fetch(request).await.map_err(refused)?;
        let present = self.ports.pages.present(&second);
        present.then_some(second).ok_or(PageError::Miss)
    }

    /// The caller found the file of page `position` gone when it opened it: the next request for
    /// the page fetches it again, once (decision 47).
    pub async fn report_missing(&self, position: u32) {
        let served = locked(&self.served).remove(&position);
        match served {
            Some(each) => self.ports.pages.missing(&each.request),
            None => self.drop_download().await,
        }
    }

    /// A downloaded file that does not decode: the download is opened again, which pauses a
    /// record that is damaged. One that still passes the length check has wrong bytes, which
    /// `downloads` does not detect (#663): its record stays, and this session reads online.
    async fn drop_download(&self) {
        self.reopen_if_downloaded().await;
        self.online_if_downloaded().await;
    }

    /// The caller found the file of page `position` there but not decodable. A page of the
    /// cache is dropped, and not asked for again in a loop (`gatuno-images` counts the reports).
    ///
    /// A downloaded page was never served from the cache: its file is reported like a missing
    /// one, so the download is opened again and a broken record is paused.
    pub async fn report_undecodable(&self, position: u32) {
        let served = locked(&self.served).remove(&position);
        match served {
            Some(each) => undecodable(&*self.ports.pages, Some(each)),
            None => self.drop_download().await,
        }
    }

    async fn online_if_downloaded(&self) {
        let plan = self.plan();
        match &*plan {
            Plan::Downloaded(_) => self.go_online().await,
            Plan::Online(_) => (),
        }
    }

    async fn reopen_if_downloaded(&self) {
        let plan = self.plan();
        match &*plan {
            Plan::Downloaded(_) => self.reopen().await,
            Plan::Online(_) => (),
        }
    }
}

/// The session of a chapter that is not downloaded: its manifest from `content`.
async fn online(ports: Ports, chapter: &ChapterId, opening: StartAt) -> Result<Session, Unopened> {
    let fetched = usable(&ports, chapter).await.map_err(failed)?;
    openable(&fetched.value)?;
    let loaded = loaded_of(&ports.texts, &fetched.value, (Source::Online, opening)).await?;
    let loaded = titled(&ports, loaded).await;
    let links = Links::of(&fetched.value);
    let plan = Plan::Online(urls_of(&fetched.value.content));
    Ok(Session::new(ports, (loaded, links), plan))
}

/// A manifest that something can be opened with. A saved one of an image or document chapter says
/// what to fetch, but the page cache is not read without the server (decision 53), so it is as good
/// as none and the server is asked for it. A saved text chapter has its text.
async fn usable(ports: &Ports, chapter: &ChapterId) -> Result<Fetched<Manifest>, ContentError> {
    let fetched = ports.manifests.manifest(chapter, Ask::Saved).await?;
    match (&fetched.value.content, fetched.origin) {
        (
            ChapterContent::Images { .. } | ChapterContent::Document { .. },
            Origin::Cache | Origin::Limited,
        ) => ports.manifests.manifest(chapter, Ask::ServerOnly).await,
        _ => Ok(fetched),
    }
}

/// The loaded state of a manifest. A text is parsed (up to 2 MiB of markup), so the work runs off
/// the async threads.
async fn loaded_of(
    texts: &Arc<dyn TextParsing>,
    manifest: &Manifest,
    (source, opening): (Source, StartAt),
) -> Result<Loaded, Unopened> {
    let (texts, manifest) = (Arc::clone(texts), manifest.clone());
    let parsed =
        tokio::task::spawn_blocking(move || Loaded::of(&manifest, (source, &opening), &*texts))
            .await;
    parsed.map_err(|_| Unopened::Failed(ErrorCode::Transient))
}

/// `loaded` with the saved title of its book and the saved names of its next chapter, read off
/// the async threads.
async fn titled(ports: &Ports, mut loaded: Loaded) -> Loaded {
    let (manifests, book) = (Arc::clone(&ports.manifests), loaded.book_id.clone());
    let found = tokio::task::spawn_blocking(move || manifests.book_title(&book)).await;
    loaded.names.book_title = found.ok().flatten();
    loaded.names.next = named(ports, loaded.neighbours.next.chapter().cloned()).await;
    loaded
}

/// The saved names of `chapter`, read off the async threads.
pub(super) async fn named(ports: &Ports, chapter: Option<ChapterId>) -> Option<ChapterName> {
    let (manifests, chapter) = (Arc::clone(&ports.manifests), chapter?);
    let found = tokio::task::spawn_blocking(move || manifests.chapter_name(&chapter)).await;
    found.ok().flatten()
}

/// Whether the server has finished the chapter.
fn openable(manifest: &Manifest) -> Result<(), Unopened> {
    match &manifest.content {
        ChapterContent::NotReady(state) => Err(Unopened::NotReady((*state).into())),
        _ => Ok(()),
    }
}

fn undecodable(pages: &dyn PageFiles, served: Option<Served>) {
    if let Some(each) = served {
        pages.undecodable(&each.request, &each.file);
    }
}

fn no_manifest(error: ContentError) {
    tracing::warn!(%error, "no manifest to read a broken download online");
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether a page the server was asked for may be asked for again.
async fn page_again(ports: &Ports, plan: &Plan, position: u32) -> bool {
    let Plan::Online(urls) = plan else {
        return false;
    };
    let Some(url) = urls.get(index_of(position)) else {
        return false;
    };
    ports.pages.may_ask_again(&request_of(url)).await
}

fn request_of(url: &str) -> PageRequest {
    PageRequest {
        resource_id: url.to_owned(),
        source: url.to_owned(),
        pace: Pace::Free,
    }
}

fn index_of(position: u32) -> usize {
    usize::try_from(position).unwrap_or(usize::MAX)
}

fn urls_of(content: &ChapterContent) -> Vec<String> {
    match content {
        ChapterContent::Images { pages } => pages.iter().map(|page| page.url.clone()).collect(),
        ChapterContent::Document { url, .. } => vec![url.clone()],
        ChapterContent::Text { .. } | ChapterContent::NotReady(_) => Vec::new(),
    }
}

/// Only a server that is away is the offline state (`READ-O2`), which reloads on its own when
/// `http` says the server answers again. A request that times out while the server is there is
/// [`ErrorCode::Transient`], a failure for Retry: no such word would follow it.
const fn failed(error: ContentError) -> Unopened {
    match error {
        ContentError::Offline | ContentError::Failed(ErrorCode::Offline) => Unopened::Offline,
        ContentError::Failed(code) => Unopened::Failed(code),
    }
}

/// The neighbours of `links` as the server and the downloads are now.
#[must_use]
pub(super) fn neighbours_of(ports: &Ports, links: &Links) -> Neighbours {
    let held = |link: &Option<ChapterId>| {
        link.as_ref()
            .map_or(Held::NotDownloaded, |chapter| ports.downloads.held(chapter))
    };
    let reach: Reach = ports.server.watch().current();
    Neighbours::resolve(links, reach, (held(&links.previous), held(&links.next)))
}

const fn refused(failure: PageFailure) -> PageError {
    match failure {
        PageFailure::TooLarge => PageError::TooLarge,
        PageFailure::NotAnImage => PageError::NotAnImage,
        PageFailure::Unreachable => PageError::Offline,
        PageFailure::Miss => PageError::Miss,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_server_that_does_not_answer_is_offline() {
        assert_eq!(failed(ContentError::Offline), Unopened::Offline);
        assert_eq!(
            failed(ContentError::Failed(ErrorCode::Offline)),
            Unopened::Offline
        );
        let transient = ErrorCode::Transient;
        assert_eq!(
            failed(ContentError::Failed(transient)),
            Unopened::Failed(transient)
        );
        let busy = ErrorCode::TooManyRequests;
        assert_eq!(failed(ContentError::Failed(busy)), Unopened::Failed(busy));
    }
}
