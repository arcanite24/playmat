//! Armament Master: "Other Kor creatures you control get +2/+2 for each Equipment attached to Armament Master."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "ArmamentMaster.ArmamentMasterEffect",
    other_kor_you_control,
    Layer::ModifyPt(bonus),
)];

/// Matches other Kor creatures on the battlefield controlled by Armament Master's controller.
fn other_kor_you_control(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    id != cx.source
        && game.obj(cx.source).zone == Zone::Battlefield
        && o.zone == Zone::Battlefield
        && o.controller == cx.controller
        && game.has_type(id, CardType::Creature)
        && game.has_subtype(id, "Kor")
}

/// Grants +2/+2 for each Equipment attached to Armament Master.
fn bonus(game: &Game, cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    let count = game
        .attachments(cx.source)
        .filter(|&att| game.obj(att).zone == Zone::Battlefield && game.has_subtype(att, "Equipment"))
        .count() as i32;
    (2 * count, 2 * count)
}
