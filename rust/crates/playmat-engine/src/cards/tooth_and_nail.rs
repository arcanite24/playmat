//! Tooth and Nail: "Choose one - Search your library for up to two creature cards, reveal them, put them into your
//! hand, then shuffle; or put up to two creature cards from your hand onto the battlefield. Entwine {2}"

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("ToothAndNail.ToothAndNailPutCreatureOnBattlefieldEffect", apply)];

/// Lets the controller choose up to two creature cards from their hand and puts them onto the battlefield together.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    let creatures: Vec<ObjId> =
        hand.iter().copied().filter(|&c| game.obj(c).is(CardType::Creature)).collect();
    let chosen = choose_cards(game, d, you, &hand, &creatures, 0, 2, "creature card")?;
    if chosen.is_empty() {
        return Some(());
    }
    game.entering_together = chosen.clone();
    let pending_before = game.pending.len();
    for &c in &chosen {
        if game.obj(c).zone == Zone::Hand {
            enter_battlefield(game, d, c, you, false);
        }
    }
    game.entering_together.clear();
    if game.pending.len() > pending_before + 1 {
        let mut fired = game.pending.split_off(pending_before);
        let key = |g: &Game, t: &StackItem| {
            let event = t.entering.unwrap_or(t.card);
            let at = chosen.iter().position(|c| *c == event).unwrap_or(chosen.len());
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
