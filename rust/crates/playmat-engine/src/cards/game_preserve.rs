//! Game Preserve: "At the beginning of your upkeep, each player reveals the top card of their library. If all cards
//! revealed this way are creature cards, put those cards onto the battlefield under their owners' control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GamePreserve.GamePreserveEffect", apply)];

/// Each player reveals the top card of their library. If at least one card was revealed and every revealed card is a
/// creature card, puts all of them onto the battlefield under their owners' control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut cards = Vec::new();
    for i in 0..seats {
        let seat = (you + i) % seats;
        if game.player(seat).lost {
            continue;
        }
        if let Some(c) = game.player(seat).library.first().copied() {
            cards.push(c);
        }
    }
    if cards.is_empty() {
        return Some(());
    }
    let src = cx.source_id();
    let zcc = game.obj(src).zcc;
    game.revealed.push(crate::state::Revealed {
        source: src,
        zcc,
        paren: false,
        cards: cards.iter().map(|&c| (c, Zone::Library)).collect(),
    });
    if cards.iter().any(|&c| !game.obj(c).def.is(CardType::Creature)) {
        return Some(());
    }
    game.entering_together = cards.clone();
    let pending_before = game.pending.len();
    for &c in &cards {
        let owner = game.obj(c).owner;
        enter_battlefield(game, d, c, owner, false);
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
