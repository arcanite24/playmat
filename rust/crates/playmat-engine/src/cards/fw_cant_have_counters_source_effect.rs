//! `CantHaveCountersSourceEffect`: "{this} can't have counters put on it." (Melira's Keepers, Tatterkite).

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("CantHaveCountersSourceEffect", Rule::CantHaveCounters(applies))];

fn applies(_game: &Game, cx: &StaticCx, id: ObjId, _counter: &str) -> bool {
    id == cx.source
}
