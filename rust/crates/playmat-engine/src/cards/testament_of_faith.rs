//! Testament of Faith: "{X}: Testament of Faith becomes an X/X Wall creature with defender in addition to its other
//! types until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "TestamentOfFaith.TestamentOfFaithEffect",
    affects,
    Layer::CardType(add_card_types),
)
.and_layers(&[Layer::Type(add_subtypes)])];

fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source && game.obj(id).zone == Zone::Battlefield
}

fn add_card_types(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<CardType> {
    vec![CardType::Creature]
}

fn add_subtypes(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<String> {
    vec!["Wall".into()]
}
