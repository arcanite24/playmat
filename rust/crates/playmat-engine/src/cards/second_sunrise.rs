//! Second Sunrise: "Each player returns to the battlefield all artifact, creature, enchantment, and land cards in
//! their graveyard that were put there from the battlefield this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SecondSunrise.SecondSunriseEffect", apply)];

/// Returns all artifact, creature, enchantment, and land cards in each player's graveyard that were put there from
/// the battlefield this turn, entering together per player in turn order starting with the controller.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let count = game.players.len();
    for i in 0..count {
        let player = (you + i) % count;
        let mut cards = Vec::new();
        for &(id, zcc, from_battlefield) in &game.watch.to_graveyard {
            if !from_battlefield || cards.contains(&id) {
                continue;
            }
            let o = game.obj(id);
            if o.owner == player
                && o.zone == Zone::Graveyard
                && o.zcc == zcc
                && (o.def.is(CardType::Artifact)
                    || o.def.is(CardType::Creature)
                    || o.def.is(CardType::Enchantment)
                    || o.def.is(CardType::Land))
            {
                cards.push(id);
            }
        }
        if cards.is_empty() {
            continue;
        }
        game.entering_together = cards.clone();
        let pending_before = game.pending.len();
        for &c in &cards {
            enter_battlefield(game, d, c, player, false);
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
    }
    Some(())
}
