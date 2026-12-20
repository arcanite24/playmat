//! Eccentric Apprentice: "At the beginning of combat on your turn, if you've completed a dungeon, up to one target
//! creature becomes a Bird with base power and toughness 1/1 and flying until end of turn."

use super::*;
use crate::card::AbilityDef;

pub const HANDLERS: &[Handler] = &[Handler::effect("EccentricApprentice.EccentricApprenticeEffect", apply)];

/// Until end of turn (as the engine's end-of-turn `BecomesCreatureTargetEffect` keeps it: the card as it was comes
/// back at cleanup, the base power and toughness a layer 7b effect with its own timestamp): layer 4
/// `removeAllCreatureTypes` and a Bird (its card types and other subtypes stay), layer 6 flying, layer 7b 1/1.
fn apply(game: &mut Game, _: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(o) = cx.obj(0).filter(|o| game.obj(*o).zone == Zone::Battlefield) else { return Some(()) };
    let old = game.obj(o).def.clone();
    let mut def = (*old).clone();
    def.subtypes.retain(|s| crate::card::NON_CREATURE_TYPES.contains(&s.as_str()));
    def.all_creature_types = false;
    def.subtypes.push("Bird".into());
    if !def.abilities.contains(&AbilityDef::FlyingAbility) {
        def.abilities.push(AbilityDef::FlyingAbility);
    }
    def.remove_pt_cda();
    def.power = 1;
    def.toughness = 1;
    let (zcc, at) = (game.obj(o).zcc, game.timestamp());
    game.base_pt_until_eot.push((o, zcc, 1, 1, at));
    let ob = game.obj_mut(o);
    if ob.until_end_of_turn_def.is_none() {
        ob.until_end_of_turn_def = Some(old);
    }
    ob.def = std::sync::Arc::new(def);
    Some(())
}
