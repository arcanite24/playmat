//! Azog, Moria's Ruin: "When Azog enters, destroy up to one other target creature. Its controller amasses
//! Goblins X, where X is that creature's power. If you controlled that creature, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AzogMoriasRuin.AzogMoriasRuinEffect", apply)
    .effects(&["new AmassEffect(1, SubType.GOBLIN)"])];

/// Destroy the target creature, its controller amasses Goblins equal to its power, and if you controlled it, draw
/// a card.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield || game.obj(target).phased_out {
        return Some(());
    }
    let player = game.obj(target).controller;
    let you = cx.controller();
    let power = game.power_toughness(target).0;
    destroy(game, target);
    if let Some(base) = cx.effects.first() {
        let mut e = base.clone();
        if let EffectDef::AmassEffect { amount, .. } = &mut e {
            *amount = Amount::Fixed(power);
        }
        cx.run_as(game, d, &[e], player);
        if d.stopped() {
            return None;
        }
    }
    if player == you {
        draw(game, you, 1);
    }
    Some(())
}
