//! Golgari Grave-Troll: "Golgari Grave-Troll enters the battlefield with a +1/+1 counter on it for each creature
//! card in your graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GolgariGraveTroll.GolgariGraveTrollEffect", apply)];

/// Adds a +1/+1 counter to the entering Golgari Grave-Troll for each creature card in its controller's graveyard.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let id = cx.source_id();
    let amount = game.player(you).graveyard.iter().filter(|c| game.has_type(**c, CardType::Creature)).count() as i32;
    if amount > 0 {
        add_counters_by(game, id, "+1/+1", amount, Some(you));
    }
    Some(())
}
