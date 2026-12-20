//! Aerial Modification: "Enchant creature or Vehicle. As long as enchanted permanent is a Vehicle, it's a creature
//! in addition to its other types. Enchanted creature gets +2/+2 and has flying."

use super::*;
use crate::card::CardType;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "BecomesCreatureIfVehicleEffect",
    is_enchanted_vehicle,
    Layer::CardType(add_creature),
)];

fn is_enchanted_vehicle(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.attached(cx.source) == Some(id) && game.has_subtype(id, "Vehicle")
}

fn add_creature(_: &Game, _: &StaticCx, _: ObjId) -> Vec<CardType> {
    vec![CardType::Creature]
}
