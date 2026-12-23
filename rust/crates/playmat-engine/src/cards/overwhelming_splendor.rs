//! Overwhelming Splendor: "Enchant player. Creatures enchanted player controls lose all abilities and have base
//! power and toughness 1/1. Enchanted player can't activate abilities that aren't mana abilities or loyalty
//! abilities."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::continuous(
        "OverwhelmingSplendor.OverwhelmingSplendorLoseAbilitiesEffect",
        affects_creatures,
        Layer::LoseAllAbilities,
    )
    .and_layers(&[Layer::SetPt(one_one)]),
    Handler::rule(
        "OverwhelmingSplendor.OverwhelmingSplendorCantActivateEffect",
        Rule::CantActivate(cant_activate),
    ),
];

fn affects_creatures(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let Some(enchanted) = game.obj(cx.source).attached_to_player else {
        return false;
    };
    let o = game.obj(id);
    o.zone == Zone::Battlefield && !o.phased_out && o.controller == enchanted && game.has_type(id, CardType::Creature)
}

fn one_one(_game: &Game, _cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    (1, 1)
}

fn cant_activate(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, index: usize) -> bool {
    let Some(enchanted) = game.obj(cx.source).attached_to_player else {
        return false;
    };
    if seat != enchanted {
        return false;
    }
    !matches!(game.obj(id).def.abilities.get(index), Some(AbilityDef::LoyaltyAbility { .. }))
}
