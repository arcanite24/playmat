//! Honor the Fallen: "Exile all creature cards from all graveyards. You gain 1 life for each card exiled this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HonorTheFallen.HonorTheFallenEffect", apply)];

/// Exiles all creature cards from every player's graveyard and gains 1 life per card that reached exile.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let mut cards = Vec::new();
    for k in 0..game.seats() {
        let p = (controller + k) % game.seats();
        if game.player(p).lost {
            continue;
        }
        for c in game.player(p).graveyard.iter().copied() {
            if game.has_type(c, crate::card::CardType::Creature) {
                cards.push(c);
            }
        }
    }
    for &c in &cards {
        game.move_to(c, Zone::Exile);
    }
    let count = cards.iter().filter(|&&c| game.obj(c).zone == Zone::Exile).count() as i32;
    if count > 0 {
        gain_life(game, controller, count);
    }
    Some(())
}
