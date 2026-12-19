//! Whiptongue Hydra: "Reach. When Whiptongue Hydra enters, destroy all creatures with flying. Put a +1/+1 counter
//! on Whiptongue Hydra for each creature destroyed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WhiptongueHydra.WhiptongueHydraEffect", apply)];

/// Destroys every creature with flying on the battlefield and puts a +1/+1 counter on the source for each creature
/// destroyed this way.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let flyers: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.has_type(o, CardType::Creature) && game.has_ability(o, &AbilityDef::FlyingAbility))
        .collect();
    let mut destroyed = 0i32;
    for c in flyers {
        if game.obj(c).zone == Zone::Battlefield {
            let zcc = game.obj(c).zcc;
            destroy(game, c);
            if game.obj(c).zone != Zone::Battlefield || game.obj(c).zcc != zcc {
                destroyed += 1;
            }
        }
    }
    if destroyed > 0 && cx.source_on_battlefield(game) {
        add_counters_by(game, cx.source_id(), "+1/+1", destroyed, Some(cx.controller()));
    }
    Some(())
}
