//! The Master, Multiplied: "Triggered abilities you control can't cause you to sacrifice or exile creature tokens
//! you control."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("TheMasterMultiplied.TheMasterMultipliedEffect", Rule::CantSacrifice(cant_sacrifice))];

fn cant_sacrifice(game: &Game, cx: &StaticCx, id: ObjId, cause_controller: Option<Seat>) -> bool {
    let o = game.obj(id);
    if o.zone != Zone::Battlefield
        || o.controller != cx.controller
        || !o.token
        || !game.has_type(id, CardType::Creature)
    {
        return false;
    }
    if cause_controller != Some(cx.controller) {
        return false;
    }
    game.resolving_item.as_ref().is_some_and(|item| {
        item.controller == cx.controller
            && (item.delayed.is_some()
                || item.ability.is_some_and(|(i, _)| {
                    matches!(game.item_def(item).abilities.get(i), Some(AbilityDef::TriggeredAbility { .. }))
                }))
    })
}
