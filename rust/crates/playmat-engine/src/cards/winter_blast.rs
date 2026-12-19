//! Winter Blast: "Tap X target creatures. Winter Blast deals 2 damage to each of those creatures with flying."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WinterBlast.WinterBlastEffect", apply)];

/// Taps each targeted creature still on the battlefield and deals 2 damage to it if it has flying.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    for creature in cx.objs(0) {
        if game.obj(creature).zone == Zone::Battlefield {
            tap(game, creature);
            if game.has_ability(creature, &AbilityDef::FlyingAbility) {
                deal_damage(game, src, Target::Obj(creature), 2, false);
            }
        }
    }
    Some(())
}
