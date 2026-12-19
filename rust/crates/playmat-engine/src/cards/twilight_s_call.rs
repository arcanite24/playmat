//! Twilight's Call: "You may cast Twilight's Call as though it had flash if you pay {2} more to cast it. Each player
//! returns all creature cards from their graveyard to the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TwilightsCall.TwilightsCallEffect", apply)];

/// Simultaneously returns all creature cards from every player's graveyard to the battlefield under their owners'
/// control (rule 101.4).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let count = game.players.len();
    let mut to_battlefield: Vec<(ObjId, Seat)> = Vec::new();
    for i in 0..count {
        let p = (you + i) % count;
        if game.player(p).lost {
            continue;
        }
        for c in game.player(p).graveyard.iter().copied() {
            if game.has_type(c, CardType::Creature) {
                to_battlefield.push((c, p));
            }
        }
    }
    if to_battlefield.is_empty() {
        return Some(());
    }
    let cards: Vec<ObjId> = to_battlefield.iter().map(|&(c, _)| c).collect();
    game.entering_together = cards.clone();
    let pending_before = game.pending.len();
    for &(c, owner) in &to_battlefield {
        enter_battlefield(game, d, c, owner, false);
        if d.stopped() {
            game.entering_together.clear();
            return None;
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
    Some(())
}
