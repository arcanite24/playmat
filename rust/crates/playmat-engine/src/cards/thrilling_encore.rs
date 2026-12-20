//! Thrilling Encore: "Put onto the battlefield under your control all creature cards in all graveyards that were
//! put there from the battlefield this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ThrillingEncore.ThrillingEncoreEffect", apply)];

/// Puts all creature cards still in any graveyard that entered from the battlefield this turn onto the battlefield
/// together under the controller's control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut cards: Vec<ObjId> = Vec::new();
    for &(id, zcc, from_battlefield) in &game.watch.to_graveyard {
        if !from_battlefield || cards.contains(&id) {
            continue;
        }
        let o = game.obj(id);
        if o.zone == Zone::Graveyard && o.zcc == zcc && o.is(CardType::Creature) {
            cards.push(id);
        }
    }
    if cards.is_empty() {
        return Some(());
    }
    game.entering_together = cards.clone();
    let pending_before = game.pending.len();
    for &c in &cards {
        if game.obj(c).zone == Zone::Graveyard {
            enter_battlefield(game, d, c, you, false);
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
    Some(())
}
