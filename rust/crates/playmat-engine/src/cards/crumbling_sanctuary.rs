//! Crumbling Sanctuary: "If damage would be dealt to a player, that player exiles that many cards from the top of
//! their library instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "CrumblingSanctuary.CrumblingSanctuaryEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)];

/// Applies to any damage that would be dealt to a player (not a prevention effect).
fn applies(_game: &Game, _cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::DamagePlayer
}

/// That player exiles that many cards from the top of their library instead; the damage is replaced.
fn replace(game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    let amount = ev.amount.max(0) as usize;
    let player = ev.player;
    let top: Vec<ObjId> = game.player(player).library.iter().take(amount).copied().collect();
    for card in top {
        game.move_to(card, Zone::Exile);
    }
    true
}
