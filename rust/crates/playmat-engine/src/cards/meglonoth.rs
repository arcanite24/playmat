//! Meglonoth: "Vigilance, trample. Whenever Meglonoth blocks a creature, Meglonoth deals damage to that creature's
//! controller equal to Meglonoth's power."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Meglonoth.MeglonothEffect", apply)];

/// Deals damage equal to Meglonoth's current power to the controller of the blocked creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(blocked) = cx.obj(0) else { return Some(()) };
    if game.obj(blocked).zone != Zone::Battlefield {
        return Some(());
    }
    let power = game.power_toughness(cx.source_id()).0;
    let controller = game.obj(blocked).controller;
    deal_damage(game, cx.source_id(), Target::Player(controller), power, false);
    Some(())
}
