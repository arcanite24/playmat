//! Paladin Elizabeth Taggerdy: "Battalion - Whenever Paladin Elizabeth Taggerdy and at least two other creatures
//! attack, draw a card, then you may put a creature card with mana value X or less from your hand onto the
//! battlefield tapped and attacking, where X is Paladin Elizabeth Taggerdy's power."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate(
    "PaladinElizabethTaggerdy.PaladinElizabethTaggerdyPredicate",
    mv_le_power,
)];

fn mv_le_power(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else {
        return false;
    };
    let o = game.obj(src);
    let power = if o.zone == Zone::Battlefield {
        game.power_toughness(src).0
    } else {
        o.power_lki.unwrap_or(0)
    };
    (game.obj(id).def.cost.mana_value() as i32) <= power
}
