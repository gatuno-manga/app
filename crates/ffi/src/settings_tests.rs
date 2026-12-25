//! The mapping of the state of the download rules to what crosses the FFI.

use gatuno_preferences::{BookType, DownloadNetwork, DownloadRules};
use gatuno_settings::domain as model;

use super::{DownloadRulesPhase, DownloadRulesState};

#[test]
fn a_state_crosses_with_one_rule_for_each_type_in_the_order_of_the_page() {
    let rules = DownloadRules::default().with(BookType::Manhua, DownloadNetwork::WifiAndMobile);
    let phase = model::Phase::Ready;
    let shown = model::Shown { phase, rules };
    let mapped = DownloadRulesState::from(model::State {
        shown,
        failed_saves: 2,
    });
    let pairs: Vec<_> = mapped
        .rules
        .iter()
        .map(|rule| (rule.book_type, rule.network))
        .collect();
    let wanted = [
        (BookType::Manga, DownloadNetwork::WifiOnly),
        (BookType::Manhwa, DownloadNetwork::WifiOnly),
        (BookType::Manhua, DownloadNetwork::WifiAndMobile),
        (BookType::Book, DownloadNetwork::WifiOnly),
        (BookType::Other, DownloadNetwork::WifiOnly),
    ];
    assert_eq!(pairs, wanted);
    assert_eq!(
        (mapped.phase, mapped.failed_saves),
        (DownloadRulesPhase::Ready, 2)
    );
}

#[test]
fn the_loading_phase_crosses() {
    let mapped = DownloadRulesPhase::from(model::Phase::Loading);
    assert_eq!(mapped, DownloadRulesPhase::Loading);
}
