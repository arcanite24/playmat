//! Vampirism: "Enchant creature. When Vampirism enters the battlefield, draw a card at the beginning of the next turn's
//! upkeep. Enchanted creature gets +1/+1 for each other creature you control. Other creatures you control get -1/-1."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "Vampirism.VampirismBoostEnchantedEffect",
    is_enchanted,
    Layer::ModifyPt(boost_by_other_creatures),
)];

/// Matches the creature enchanted by Vampirism while both remain on the battlefield.
fn is_enchanted(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(id).zone == Zone::Battlefield
        && game.attached(cx.source) == Some(id)
}

/// Gives +1/+1 for each creature controlled by Vampirism's controller minus one.
fn boost_by_other_creatures(game: &Game, cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    let count = game
        .battlefield
        .iter()
        .filter(|&&o| {
            let p = game.obj(o);
            p.zone == Zone::Battlefield && p.controller == cx.controller && game.has_type(o, CardType::Creature)
        })
        .count() as i32
        - 1;
    let bonus = count.max(0);
    (bonus, bonus)
}
