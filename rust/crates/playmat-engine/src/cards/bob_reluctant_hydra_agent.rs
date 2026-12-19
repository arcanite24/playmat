//! Bob, Reluctant HYDRA Agent: "Whenever Bob attacks alone, return him to his owner's hand. If you do, each opponent
//! loses 2 life and you gain 2 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BobReluctantHYDRAAgent.BobReluctantHYDRAAgentEffect", apply)];

/// Returns the source to its owner's hand if it is still on the battlefield; if it moved to hand, each opponent loses
/// 2 life and the controller gains 2 life.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    game.move_to(src, Zone::Hand);
    if game.obj(src).zone != Zone::Hand {
        return Some(());
    }
    let controller = cx.controller();
    for opp in game.opponents_of(controller) {
        lose_life(game, opp, 2);
    }
    gain_life(game, controller, 2);
    Some(())
}
