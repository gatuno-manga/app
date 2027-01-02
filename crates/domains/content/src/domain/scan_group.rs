//! The groups a chapter is credited to. Their names and links come from the websites the server
//! scrapes, so neither is trusted: the constructor is the only way to have a group.

/// The most characters of the name of a group.
pub const SCAN_GROUP_NAME_LIMIT: usize = 100;

/// A group that translated and published a chapter.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ScanGroup {
    name: String,
    link: Option<String>,
}

impl ScanGroup {
    /// The group called `name` with its page at `address`. The name is trimmed and cut at
    /// [`SCAN_GROUP_NAME_LIMIT`] characters; `None` when nothing is left of it. An address that
    /// is not an `http` or `https` URL gives a group with no link.
    #[must_use]
    pub fn new(name: &str, address: Option<&str>) -> Option<Self> {
        let cut: String = name.trim().chars().take(SCAN_GROUP_NAME_LIMIT).collect();
        // The cut can end in a space.
        let name = cut.trim_end().to_owned();
        let link = address.map(str::trim).filter(|text| is_web(text));
        (!name.is_empty()).then(|| Self {
            name,
            link: link.map(str::to_owned),
        })
    }

    /// The name: never empty.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The page of the group, an `http` or `https` URL.
    #[must_use]
    pub fn link(&self) -> Option<&str> {
        self.link.as_deref()
    }
}

/// Whether `text` is an `http` or `https` URL with a host. A space or a control character inside
/// is refused: a URL parser may drop it and read another address than the one checked here.
fn is_web(text: &str) -> bool {
    let clean = !text
        .chars()
        .any(|chr| chr.is_whitespace() || chr.is_control());
    let web = text.split_once("://").is_some_and(|(scheme, rest)| {
        let known = ["http", "https"]
            .iter()
            .any(|name| scheme.eq_ignore_ascii_case(name));
        known && !rest.is_empty() && !rest.starts_with(['/', '\\', '?', '#'])
    });
    clean && web
}

#[cfg(test)]
mod tests {
    use crate::domain::{SCAN_GROUP_NAME_LIMIT, ScanGroup};

    /// The link of a group at `address`, empty for none.
    fn link_of(address: &str) -> String {
        let group = ScanGroup::new("Group", Some(address)).expect("a named group");
        group.link().unwrap_or_default().to_owned()
    }

    #[test]
    fn a_web_address_is_the_link() {
        let web = ["https://scan.example/a?b=1#c", "HTTP://scan.example"];
        assert_eq!(web.map(link_of), web);
        assert_eq!(link_of(" https://scan.example\n"), "https://scan.example");
    }

    #[test]
    fn any_other_address_is_no_link() {
        let others = [
            "",
            "scan.example",
            "//scan.example",
            "/groups/1",
            "https:",
            "https://",
            "https:///path",
            "https:scan.example",
            "javascript:alert(1)",
            "javascript://scan.example/%0aalert(1)",
            "java\nscript:alert(1)",
            "intent://scan.example#Intent;scheme=https;end",
            "file:///etc/hosts",
            "content://media",
            "https://scan.example/\u{0}",
            "https://scan.example/a b",
            "xhttps://scan.example",
        ];
        let linked = others.into_iter().filter(|each| !link_of(each).is_empty());
        assert_eq!(linked.collect::<Vec<_>>(), [""; 0]);
    }

    #[test]
    fn a_name_is_trimmed_and_cut_by_characters() {
        let name = |text: &str| ScanGroup::new(text, None).map(|group| group.name().to_owned());
        assert_eq!(name("  Ação Scans\n").as_deref(), Some("Ação Scans"));
        let limit = SCAN_GROUP_NAME_LIMIT;
        assert_eq!(name(&"ç".repeat(limit)), Some("ç".repeat(limit)));
        assert_eq!(name(&"ç".repeat(limit + 1)), Some("ç".repeat(limit)));
        let spaced = format!("{} end", "a".repeat(limit - 1));
        assert_eq!(name(&spaced), Some("a".repeat(limit - 1)));
    }

    #[test]
    fn a_group_with_no_name_is_none() {
        let named = |name| ScanGroup::new(name, Some("https://scan.example"));
        assert_eq!(["", " \t\n"].map(named), [None, None]);
    }
}
