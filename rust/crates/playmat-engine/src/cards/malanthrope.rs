//! Malanthrope: "Flying. Scavenge the Dead - When Malanthrope enters, exile target player's graveyard. Put a +1/+1
//! counter on Malanthrope for each creature card exiled this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Malanthrope.MalanthropeEffect", apply)];

/// Exiles the targeted player's graveyard and puts a +1/+1 counter on the source for each creature card exiled.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(player) = cx.player(0) else { return Some(()) };
    let graveyard = game.player(player).graveyard.clone();
    if graveyard.is_empty() {
        return Some(());
    }
    let count = graveyard.iter().filter(|&&c| game.obj(c).is(CardType::Creature)).count() as i32;
    for c in graveyard {
        game.move_to(c, Zone::Exile);
    }
    if cx.source_on_battlefield(game) && count > 0 {
        put_counters(game, cx.source_id(), "+1/+1", count, you);
    }
    Some(())
}
