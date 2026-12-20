//! Unerring Sling: "{3}, {T}, Tap an untapped creature you control: Unerring Sling deals damage equal to the tapped
//! creature's power to target attacking or blocking creature with flying."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("UnerringSling.UnerringSlingEffect", apply)];

/// Deals damage equal to the power of the creature tapped for the activation cost to the targeted creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let Some(&tapped) = cx.item.tapped_for_cost.first() else { return Some(()) };
    let dmg = game.power_toughness(tapped).0;
    deal_damage(game, cx.source_id(), Target::Obj(target), dmg, false);
    Some(())
}
