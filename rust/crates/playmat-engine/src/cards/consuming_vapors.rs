//! Consuming Vapors: "Target player sacrifices a creature. You gain life equal to that creature's toughness."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ConsumingVapors.ConsumingVaporsEffect", apply)];

/// Target player sacrifices a creature they control, then the spell's controller gains life equal to that creature's
/// last known toughness.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.player(0) else { return Some(()) };
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|o| {
            game.obj(*o).controller == target && !game.obj(*o).phased_out && game.has_type(*o, CardType::Creature)
        })
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    let chosen = choose_cards_rounds_rule(game, d, target, &creatures, 1, 1, "sacrifice")?;
    if let Some(&c) = chosen.first() {
        if game.obj(c).zone == Zone::Battlefield {
            let toughness = game.power_toughness(c).1;
            sacrifice(game, c);
            if toughness > 0 {
                gain_life(game, cx.controller(), toughness);
            }
        }
    }
    Some(())
}
