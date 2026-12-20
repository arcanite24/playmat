//! Teferi's Moat: "As Teferi's Moat enters the battlefield, choose a color. Creatures of the chosen color without
//! flying can't attack you."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "TeferisMoat.TeferisMoatRestrictionEffect",
    applies,
    &[Restrict::CantAttack(always)],
)];

/// Matches opponents' creatures of the chosen color without flying (in a duel, you are their attacking target).
fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    let Some(color) = super::hall_of_triumph::chosen_color(game, cx.source) else {
        return false;
    };
    let o = game.obj(id);
    o.zone == Zone::Battlefield
        && cx.opponent(o.controller)
        && game.has_type(id, CardType::Creature)
        && !game.has_ability(id, &AbilityDef::FlyingAbility)
        && game.colors(id).contains(&color)
}

fn always(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}
