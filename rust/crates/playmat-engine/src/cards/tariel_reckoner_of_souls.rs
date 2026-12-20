//! Tariel, Reckoner of Souls: "{T}: Choose a creature card at random from target opponent's graveyard. Put that card
//! onto the battlefield under your control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TarielReckonerOfSouls.TarielReckonerOfSoulsEffect", apply)];

/// Chooses a random creature card from the target opponent's graveyard and puts it onto the battlefield under the
/// controller's control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let creatures: Vec<ObjId> = game
        .player(opp)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| game.has_type(c, CardType::Creature))
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    let idx = if creatures.len() > 1 { game.rng.next_int_bound(creatures.len() as i32) as usize } else { 0 };
    let card = creatures[idx];
    put_onto_battlefield(game, d, card, you);
    if d.stopped() {
        return None;
    }
    Some(())
}
