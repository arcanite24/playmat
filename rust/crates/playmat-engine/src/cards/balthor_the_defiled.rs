//! Balthor the Defiled: "Minion creatures get +1/+1. {B}{B}{B}, Exile Balthor the Defiled: Each player returns all
//! black and all red creature cards from their graveyard to the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BalthorTheDefiled.BalthorTheDefiledEffect", apply)];

/// Collects all black and all red creature cards in every active player's graveyard (starting with the controller)
/// and puts them onto the battlefield together under their owners' control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut cards = Vec::new();
    for k in 0..seats {
        let p = (you + k) % seats;
        if game.player(p).lost {
            continue;
        }
        for c in game.player(p).graveyard.clone() {
            if game.obj(c).is(CardType::Creature)
                && game.colors(c).iter().any(|col| matches!(col, Color::B | Color::R))
            {
                cards.push(c);
            }
        }
    }
    if cards.is_empty() {
        return Some(());
    }
    game.entering_together = cards.clone();
    let pending_before = game.pending.len();
    for &c in &cards {
        if game.obj(c).zone == Zone::Graveyard {
            let owner = game.obj(c).owner;
            put_onto_battlefield(game, d, c, owner);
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
    (!d.stopped()).then_some(())
}
