//! Boxing Ring: "Whenever a creature you control enters, it fights up to one target creature you don't control with
//! the same mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BoxingRing.BoxingRingFightEffect", apply)];

/// The entering creature fights the targeted opponent's creature if both are still creatures on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(a) = cx.item.entering else { return Some(()) };
    let Some(b) = cx.obj(0) else { return Some(()) };
    let is_creature = |g: &Game, id: ObjId| g.obj(id).zone == Zone::Battlefield && g.has_type(id, CardType::Creature);
    if is_creature(game, a) && is_creature(game, b) {
        let pa = game.power_toughness(a).0;
        let pb = game.power_toughness(b).0;
        deal_damage(game, b, Target::Obj(a), pb, false);
        deal_damage(game, a, Target::Obj(b), pa, false);
        fire_fight_triggers(game, a, b);
    }
    Some(())
}
