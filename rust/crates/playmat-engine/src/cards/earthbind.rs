//! Earthbind: "When Earthbind enters the battlefield, if enchanted creature has flying, Earthbind deals 2 damage to
//! that creature and Earthbind gains 'Enchanted creature loses flying.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Earthbind.EarthbindEffect", apply)];

/// deals 2 damage to the enchanted creature if it has flying (losing flying is the separate attached static effect)
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(enchanted) = game.attached(cx.source_id()) else { return Some(()) };
    if game.has_ability(enchanted, &AbilityDef::FlyingAbility) {
        deal_damage(game, cx.source_id(), Target::Obj(enchanted), 2, false);
    }
    Some(())
}
