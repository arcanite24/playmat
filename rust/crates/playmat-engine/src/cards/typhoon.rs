//! Typhoon: "Typhoon deals damage to each opponent equal to the number of Islands that player controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Typhoon.TyphoonEffect", apply)];

/// Deals damage to each living opponent equal to the number of Islands they control.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    for opp in game.opponents_of(you) {
        let amount = game
            .battlefield
            .iter()
            .filter(|&&p| game.obj(p).controller == opp && game.has_subtype(p, "Island"))
            .count() as i32;
        if amount > 0 {
            deal_damage(game, src, Target::Player(opp), amount, false);
        }
    }
    Some(())
}
