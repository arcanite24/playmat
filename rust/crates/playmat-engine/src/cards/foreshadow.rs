//! Foreshadow: "Choose a card name, then target opponent mills a card. If a card with the chosen name was milled this
//! way, you draw a card. Draw a card at the beginning of the next turn's upkeep."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Foreshadow.ForeshadowEffect", apply)];

/// Target opponent mills a card; if it matches the chosen card name stored on the source, the controller draws a
/// card.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let Some(name) = game.obj(cx.source_id()).chosen_name.clone().filter(|n| !n.is_empty()) else {
        return Some(());
    };
    let top: Vec<ObjId> = game.player(opp).library.iter().take(1).copied().collect();
    note(game, EventKind::Milled, Some(opp), None, None, top.len() as i32);
    let mut matched = false;
    for c in top {
        game.move_to(c, Zone::Graveyard);
        if game.obj(c).name() == name {
            matched = true;
        }
    }
    if matched {
        dredge_or_draw(game, d, you, 1);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
