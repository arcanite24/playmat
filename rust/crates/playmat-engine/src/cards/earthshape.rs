//! Earthshape: "Earthbend 3. Then each creature you control with power less than or equal to that land's power gains
//! hexproof and indestructible until end of turn. You gain hexproof until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Earthshape.EarthshapeEffect", apply)];

/// Earthbends the target land 3, then grants hexproof and indestructible until end of turn to each creature you
/// control with power less than or equal to that land's power.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let earthbend = EffectDef::EarthbendTargetEffect { amount: crate::card::Amount::Fixed(3) };
    cx.run_on(game, d, &[earthbend], vec![Target::Obj(target)]);
    if d.stopped() {
        return None;
    }
    let max_power = game.power_toughness(target).0;
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            game.obj(p).controller == you
                && game.has_type(p, CardType::Creature)
                && game.power_toughness(p).0 <= max_power
        })
        .collect();
    for p in creatures {
        grant(game, p, &AbilityDef::HexproofAbility);
        grant(game, p, &AbilityDef::IndestructibleAbility);
    }
    Some(())
}
