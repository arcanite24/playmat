//! Karn, the Great Creator: "Activated abilities of artifacts your opponents control can't be activated. +1: Until
//! your next turn, up to one target noncreature artifact becomes an artifact creature with power and toughness each
//! equal to its mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::rule(
        "KarnTheGreatCreator.KarnTheGreatCreatorCantActivateEffect",
        Rule::CantUseActivatedAbilities(cant_use_activated),
    ),
    Handler::continuous(
        "KarnTheGreatCreator.KarnTheGreatCreatorAnimateEffect",
        is_target,
        Layer::CardType(add_creature),
    )
    .and_layers(&[Layer::SetPt(mv_pt)])
    .until_your_next_turn(),
];

fn cant_use_activated(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(id).zone == Zone::Battlefield
        && game.obj(id).controller != cx.controller
        && game.has_type(id, CardType::Artifact)
}

fn is_target(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

fn add_creature(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<CardType> {
    vec![CardType::Creature]
}

fn mv_pt(game: &Game, _cx: &StaticCx, id: ObjId) -> (i32, i32) {
    let mv = game.obj(id).def.mana_value() as i32;
    (mv, mv)
}
