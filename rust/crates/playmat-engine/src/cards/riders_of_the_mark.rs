//! Riders of the Mark: "At the beginning of your end step, if Riders of the Mark attacked this turn, return it to
//! its owner's hand. If you do, create a number of 1/1 white Human Soldier creature tokens equal to its toughness."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("RidersOfTheMark.RidersOfTheMarkEffect", apply).tokens(&["HumanSoldierToken"])];

/// Returns the source permanent to its owner's hand and, if it moved there, creates that many 1/1 white Human
/// Soldier creature tokens equal to its toughness before it left.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let toughness = game.power_toughness(src).1;
    game.move_to(src, Zone::Hand);
    if game.obj(src).zone != Zone::Hand {
        return Some(());
    }
    if toughness > 0 {
        cx.create_tokens(game, d, &cx.tokens[0], toughness);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
