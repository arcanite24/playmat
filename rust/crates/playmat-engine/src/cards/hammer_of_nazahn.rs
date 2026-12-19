//! Hammer of Nazahn: "Whenever Hammer of Nazahn or another Equipment you control enters, you may attach that
//! Equipment to target creature you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HammerOfNazahn.HammerOfNazahnEffect", apply)];

/// Attaches the entering Equipment to the targeted creature if both are still on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let equipment = cx.item.entering.unwrap_or_else(|| cx.source_id());
    let Some(target_creature) = cx.obj(0) else { return Some(()) };
    if game.obj(equipment).zone == Zone::Battlefield && game.obj(target_creature).zone == Zone::Battlefield {
        let zcc = game.obj(target_creature).zcc;
        game.attach_to(equipment, target_creature, zcc);
    }
    Some(())
}
