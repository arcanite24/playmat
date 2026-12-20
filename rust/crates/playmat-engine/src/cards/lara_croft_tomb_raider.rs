//! Lara Croft, Tomb Raider: "Whenever Lara Croft attacks, exile up to one target legendary artifact card or legendary
//! land card from a graveyard and put a discovery counter on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LaraCroftTombRaider.LaraCroftTombRaiderExileEffect", apply)];

/// Exiles the targeted card from a graveyard and puts a discovery counter on it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else { return Some(()) };
    game.move_to(card, Zone::Exile);
    add_counters_by(game, card, "discovery", 1, Some(cx.controller()));
    Some(())
}
