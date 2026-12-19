//! Sudden Salvation: "Choose up to three target permanent cards in graveyards that were put there from the
//! battlefield this turn. Return them to the battlefield tapped under their owners' control. You draw a card for each
//! opponent who controls one or more of those permanents."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SuddenSalvation.SuddenSalvationEffect", apply)];

/// Returns the targeted permanent cards from graveyards to the battlefield tapped under their owners' control, then
/// draws a card for each opponent who controls at least one of those permanents.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> =
        cx.objs(0).into_iter().filter(|&c| game.obj(c).zone == Zone::Graveyard).collect();
    if cards.is_empty() {
        return Some(());
    }
    game.entering_together = cards.clone();
    let pending_before = game.pending.len();
    for &c in &cards {
        let owner = game.obj(c).owner;
        enter_battlefield(game, d, c, owner, false);
        if game.obj(c).zone == Zone::Battlefield {
            game.obj_mut(c).tapped = true;
        }
    }
    game.entering_together.clear();
    if game.pending.len() > pending_before + 1 {
        let mut fired = game.pending.split_off(pending_before);
        let key = |g: &Game, t: &StackItem| {
            let event = t.entering.unwrap_or(t.card);
            let at = cards.iter().position(|c| *c == event).unwrap_or(cards.len());
            (at, g.trigger_key(t))
        };
        fired.sort_by_key(|t| key(game, t));
        game.pending.extend(fired);
    }
    if d.stopped() {
        return None;
    }
    let mut opp_controllers: Vec<Seat> = Vec::new();
    for &c in &cards {
        let o = game.obj(c);
        if o.zone == Zone::Battlefield && o.controller != you && !opp_controllers.contains(&o.controller) {
            opp_controllers.push(o.controller);
        }
    }
    if !opp_controllers.is_empty() {
        draw(game, you, opp_controllers.len());
    }
    Some(())
}
