//! One Ring to Rule Them All:
//! - I: "The Ring tempts you, then each player mills cards equal to your Ring-bearer's power."
//! - III: "Each opponent loses 1 life for each creature card in that player's graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::value("OneRingToRuleThemAll.OneRingToRuleThemAllValue", ring_bearer_power),
    Handler::effect("OneRingToRuleThemAll.OneRingToRuleThemAllEffect", chapter_three),
];

fn ring_bearer_power(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    let Some(bearer) = game
        .battlefield
        .iter()
        .copied()
        .find(|&id| game.obj(id).controller == you && game.obj(id).ring_bearer)
    else {
        return 0;
    };
    game.power_toughness(bearer).0
}

fn chapter_three(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    for seat in 0..game.seats() {
        if seat == you || game.player(seat).lost {
            continue;
        }
        let count = game
            .player(seat)
            .graveyard
            .iter()
            .filter(|&&id| game.obj(id).def.is(CardType::Creature))
            .count() as i32;
        if count > 0 {
            lose_life(game, seat, count);
        }
    }
    Some(())
}
