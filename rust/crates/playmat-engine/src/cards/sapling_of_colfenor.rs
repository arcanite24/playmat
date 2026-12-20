//! Sapling of Colfenor: "Whenever Sapling of Colfenor attacks, reveal the top card of your library. If it's a
//! creature card, you gain life equal to that card's toughness, lose life equal to its power, then put it into your
//! hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SaplingOfColfenor.SaplingOfColfenorEffect", apply)];

/// Reveals the top card of your library; if it is a creature card, gains life equal to its toughness, loses life
/// equal to its power, and puts it into your hand.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let Some(card) = game.player(you).library.first().copied() else {
        return Some(());
    };
    let zcc = game.obj(src).zcc;
    game.revealed.push(crate::state::Revealed {
        source: src,
        zcc,
        paren: false,
        cards: vec![(card, Zone::Library)],
    });
    if game.has_type(card, CardType::Creature) {
        let (power, toughness) = game.power_toughness(card);
        gain_life(game, you, toughness);
        lose_life_by(game, you, power, Some(src), false);
        game.move_to(card, Zone::Hand);
    }
    Some(())
}
