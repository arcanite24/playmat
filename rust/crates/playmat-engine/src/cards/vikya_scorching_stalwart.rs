//! Vikya, Scorching Stalwart: "{4}{R}, {Q}, Discard a card: Vikya deals damage equal to its power to any target. If
//! excess damage was dealt to a creature this way, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("VikyaScorchingStalwart.VikyaScorchingStalwartEffect", apply)];

/// Deals damage equal to the source's power to any target. If excess damage was dealt to a creature this way, draws a
/// card for the controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let amount = game.power_toughness(src).0;
    if amount < 1 {
        return Some(());
    }
    let Some(target) = cx.target(0) else { return Some(()) };
    match target {
        Target::Player(p) => {
            deal_damage(game, src, Target::Player(p), amount, false);
        }
        Target::Obj(o) => {
            if !game.has_type(o, CardType::Creature) {
                deal_damage(game, src, Target::Obj(o), amount, false);
            } else {
                let before = game.watch.damage.len();
                deal_damage(game, src, Target::Obj(o), amount, false);
                let excess: i32 = game.watch.damage[before..]
                    .iter()
                    .filter(|s| s.to == Target::Obj(o) && s.excess > 0)
                    .map(|s| s.excess)
                    .sum();
                if excess > 0 {
                    draw(game, cx.controller(), 1);
                }
            }
        }
    }
    Some(())
}
