//! The closed enums of the settings. Each has a wire name used in the file and in the protected
//! entries; a name the build does not know reads as `None` and the caller falls back to the
//! default. No Boolean fields and no floats: a choice is an enum, a number is an integer.

/// Declares a closed enum with its wire names and its default.
macro_rules! wire_enum {
    ($(#[$meta:meta])* $name:ident { $($(#[$vmeta:meta])* $variant:ident => $wire:literal),+ $(,)? } default $default:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $name {
            $($(#[$vmeta])* $variant),+
        }

        impl $name {
            /// The name stored in the file.
            #[must_use]
            pub const fn as_wire(self) -> &'static str {
                match self {
                    $(Self::$variant => $wire),+
                }
            }

            /// The value with this wire name, or `None` for a name this build does not know.
            #[must_use]
            pub fn from_wire(wire: &str) -> Option<Self> {
                match wire {
                    $($wire => Some(Self::$variant),)+
                    _ => None,
                }
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::$default
            }
        }
    };
}

wire_enum! {
    /// The theme choice (`SET-C1`, `SET-C2`). Default: follow the system.
    Theme {
        /// Follow the system setting.
        System => "system",
        /// Always light.
        Light => "light",
        /// Always dark.
        Dark => "dark",
        /// Always dark, on a black background.
        TrueDark => "true_dark",
        /// Always the Dracula palette.
        Dracula => "dracula",
        /// Always the slate palette.
        Slate => "slate",
    } default System
}

wire_enum! {
    /// Whether sensitive content is shown (`SET-C3`). Default: hidden.
    SensitiveContent {
        /// Sensitive content is hidden.
        Hidden => "hidden",
        /// Sensitive content is shown.
        Shown => "shown",
    } default Hidden
}

wire_enum! {
    /// The networks a download may use (the value half of `DOWN-C13`). Default: Wi-Fi only.
    DownloadNetwork {
        /// Wi-Fi only.
        WifiOnly => "wifi_only",
        /// Wi-Fi and mobile data.
        WifiAndMobile => "wifi_and_mobile",
    } default WifiOnly
}

wire_enum! {
    /// The book types that have their own download rule.
    BookType {
        /// Manga.
        Manga => "manga",
        /// Manhwa.
        Manhwa => "manhwa",
        /// Manhua.
        Manhua => "manhua",
        /// Book.
        Book => "book",
        /// Any other type.
        Other => "other",
    } default Other
}

impl BookType {
    /// Every book type, in file order.
    pub const ALL: [Self; 5] = [
        Self::Manga,
        Self::Manhwa,
        Self::Manhua,
        Self::Book,
        Self::Other,
    ];
}

wire_enum! {
    /// The app lock switch (`LOCK-C9`). Default: off.
    LockMode {
        /// The lock is off.
        Disabled => "off",
        /// The lock is on.
        Enabled => "on",
    } default Disabled
}

wire_enum! {
    /// Whether the device credential may replace the biometric (`LOCK-C9`). Default: allowed.
    DeviceCredential {
        /// The device credential is allowed.
        Allowed => "allowed",
        /// Only the biometric is accepted.
        Denied => "denied",
    } default Allowed
}

/// Whether the settings file was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileState {
    /// The values are those of the file, or the defaults because there is none.
    Read,
    /// The file exists and could not be read: the values are the defaults, not the saved ones.
    Unread,
}

/// The download rule of each book type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DownloadRules {
    manga: DownloadNetwork,
    manhwa: DownloadNetwork,
    manhua: DownloadNetwork,
    book: DownloadNetwork,
    other: DownloadNetwork,
}

impl DownloadRules {
    /// The rule of `book_type`.
    #[must_use]
    pub const fn get(&self, book_type: BookType) -> DownloadNetwork {
        match book_type {
            BookType::Manga => self.manga,
            BookType::Manhwa => self.manhwa,
            BookType::Manhua => self.manhua,
            BookType::Book => self.book,
            BookType::Other => self.other,
        }
    }

    /// A copy with the rule of `book_type` replaced.
    #[must_use]
    pub const fn with(mut self, book_type: BookType, network: DownloadNetwork) -> Self {
        match book_type {
            BookType::Manga => self.manga = network,
            BookType::Manhwa => self.manhwa = network,
            BookType::Manhua => self.manhua = network,
            BookType::Book => self.book = network,
            BookType::Other => self.other = network,
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use crate::domain::values::{BookType, DownloadNetwork, DownloadRules, Theme};

    #[test]
    fn a_wire_name_round_trips_and_an_unknown_one_is_none() {
        let names = ["system", "light", "dark", "true_dark", "dracula", "slate"];
        let themes = names.map(|name| Theme::from_wire(name).map(Theme::as_wire));
        assert_eq!(themes, names.map(Some));
        assert_eq!(Theme::from_wire("sepia"), None);
    }

    #[test]
    fn a_rule_is_replaced_for_one_book_type_only() {
        let rules = DownloadRules::default().with(BookType::Book, DownloadNetwork::WifiAndMobile);
        assert_eq!(rules.get(BookType::Book), DownloadNetwork::WifiAndMobile);
        assert_eq!(rules.get(BookType::Manga), DownloadNetwork::WifiOnly);
    }
}
