//! Forsworn Paladin: "If mana from a Treasure was spent to activate this ability,
//! that creature also gains deathtouch until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ForswornPaladin.ForswornPaladinEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if game.obj(cx.source_id()).treasure_spent > 0 {
        for o in cx.objs(0) {
            if game.obj(o).zone == Zone::Battlefield {
                grant(game, o, &AbilityDef::DeathtouchAbility);
            }
        }
    }
    Some(())
}
