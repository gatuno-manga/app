//! The groups a chapter is credited to. Their names and links come from the websites the server
//! scrapes, so neither is trusted: the constructor is the only way to have a group.

use gatuno_core::LinkTarget;

/// The most characters of the name of a group.
pub const SCAN_GROUP_NAME_LIMIT: usize = 100;

/// A group that translated and published a chapter.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ScanGroup {
    name: String,
    link: Option<LinkTarget>,
}

impl ScanGroup {
    /// The group called `name` with its page at `address`. The name is trimmed and cut at
    /// [`SCAN_GROUP_NAME_LIMIT`] characters; `None` when nothing is left of it. An address that
    /// [`LinkTarget`] refuses gives a group with no link.
    #[must_use]
    pub fn new(name: &str, address: Option<&str>) -> Option<Self> {
        let cut: String = name.trim().chars().take(SCAN_GROUP_NAME_LIMIT).collect();
        // The cut can end in a space.
        let name = cut.trim_end().to_owned();
        let link = address.and_then(|raw| LinkTarget::new(raw).ok());
        (!name.is_empty()).then_some(Self { name, link })
    }

    /// The name: never empty.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The page of the group.
    #[must_use]
    pub fn link(&self) -> Option<&str> {
        self.link.as_ref().map(LinkTarget::as_str)
    }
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
        let web = ["https://scan.example/a?b=1#c", "http://scan.example"];
        assert_eq!(web.map(link_of), web);
        assert_eq!(link_of(" HTTPS://scan.example\n"), "https://scan.example");
    }

    #[test]
    fn an_address_the_link_rule_refuses_is_no_link() {
        let others = [
            "javascript:alert(1)",
            "intent://scan.example#Intent;scheme=https;end",
            "https://ana@scan.example",
            "https://scan.example/a b",
            "https://scan.example/\u{202e}gpj",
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
