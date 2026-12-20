//! Samite Elder: "{T}: Creatures you control gain protection from the colors of target permanent you control until
//! end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SamiteElder.SamiteElderEffect", apply)];

/// Grants protection from each color of the targeted permanent until end of turn to every creature you control.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let colors = game.colors(target);
    if colors.is_empty() {
        return Some(());
    }
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|o| game.obj(*o).controller == you && game.has_type(*o, CardType::Creature))
        .collect();
    for c in colors {
        let ability = AbilityDef::ProtectionFromColorAbility { c };
        for creature in &creatures {
            grant(game, *creature, &ability);
        }
    }
    Some(())
}
