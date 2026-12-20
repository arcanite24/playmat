//! `ReplaceTreasureWithAdditionalEffect`: "If you would create one or more Treasure tokens, instead create those
//! tokens plus an additional Treasure token." (Xorn, Jolene, the Plunder Queen).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "ReplaceTreasureWithAdditionalEffect",
    &[EventType::CreateToken],
    applies,
    replace,
)];

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::CreateToken
        && ev.player == cx.controller
        && ev.amount > 0
        && ev
            .token
            .as_ref()
            .is_some_and(|t| t.subtypes.iter().any(|s| s.eq_ignore_ascii_case("Treasure")))
}

fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount += 1;
    false
}
