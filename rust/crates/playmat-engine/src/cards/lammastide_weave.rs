//! Lammastide Weave: "Choose a card name, then target player mills a card. If a card with the chosen name was milled
//! this way, you gain life equal to its mana value. Draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LammastideWeave.LammastideWeaveEffect", apply)];

/// Target player mills a card; if it matches the chosen card name stored on the source, the controller gains life
/// equal to that card's mana value.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.player(0) else { return Some(()) };
    let Some(name) = game.obj(cx.source_id()).chosen_name.clone().filter(|n| !n.is_empty()) else {
        return Some(());
    };
    let top: Vec<ObjId> = game.player(target).library.iter().take(1).copied().collect();
    if !top.is_empty() {
        note(game, EventKind::Milled, Some(target), None, None, top.len() as i32);
    }
    for c in top {
        game.move_to(c, Zone::Graveyard);
        if game.obj(c).name() == name {
            let mv = game.obj(c).def.mana_value() as i32;
            gain_life(game, cx.controller(), mv);
        }
    }
    Some(())
}
