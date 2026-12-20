//! Incite Hysteria: "Radiance - Until end of turn, target creature and each other creature that shares a color with it
//! gain \"This creature can't block.\""

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("InciteHysteria.InciteHysteriaEffect", apply)];

/// Grants "this creature can't block" until end of turn to the target creature and every other creature sharing a
/// color with it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let target = cx.obj(0)?;
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let colors = game.colors(target);
    if colors.is_empty() {
        return Some(());
    }
    for p in game.battlefield.iter().copied().collect::<Vec<_>>() {
        if game.has_type(p, CardType::Creature) && game.colors(p).iter().any(|c| colors.contains(c)) {
            grant(game, p, &AbilityDef::CantBlockAbility);
        }
    }
    Some(())
}
