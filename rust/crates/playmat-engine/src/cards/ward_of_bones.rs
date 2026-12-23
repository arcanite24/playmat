//! Ward of Bones: "Each opponent who controls more creatures than you can't cast creature spells. The same is true
//! for artifacts and enchantments. Each opponent who controls more lands than you can't play lands."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::rule(
    "WardOfBones.WardOfBonesEffect",
    Rule::Several(&[Rule::CantCast(cant_cast), Rule::CantPlayLands(cant_play_lands)]),
)];

fn count_type(game: &Game, seat: Seat, ty: CardType) -> usize {
    game.battlefield
        .iter()
        .filter(|&&o| game.obj(o).controller == seat && game.has_type(o, ty))
        .count()
}

fn cant_cast(game: &Game, cx: &StaticCx, seat: Seat, _: ObjId, face: &CardDef) -> bool {
    if seat == cx.controller {
        return false;
    }
    let check = |ty| {
        face.types.contains(&ty) && count_type(game, seat, ty) > count_type(game, cx.controller, ty)
    };
    check(CardType::Creature) || check(CardType::Artifact) || check(CardType::Enchantment)
}

fn cant_play_lands(game: &Game, cx: &StaticCx, seat: Seat) -> bool {
    seat != cx.controller && count_type(game, seat, CardType::Land) > count_type(game, cx.controller, CardType::Land)
}
