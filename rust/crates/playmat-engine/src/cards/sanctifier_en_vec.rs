//! Sanctifier en-Vec: "Protection from black and from red. When Sanctifier en-Vec enters the battlefield, exile all
//! cards that are black or red from all graveyards. If a black or red permanent, spell, or card not on the
//! battlefield would be put into a graveyard, exile it instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "SanctifierEnVec.SanctifierEnVecEffect",
    &[EventType::ZoneChange],
    applies,
    replace,
)];

fn applies(game: &Game, _cx: &StaticCx, ev: &Event) -> bool {
    if ev.to != Some(Zone::Graveyard) {
        return false;
    }
    let Some(id) = ev.target else { return false };
    let colors = game.colors(id);
    colors.contains(&Color::B) || colors.contains(&Color::R)
}

fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.to = Some(Zone::Exile);
    false
}
