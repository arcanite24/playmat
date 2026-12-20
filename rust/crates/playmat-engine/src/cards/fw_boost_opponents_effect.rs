//! `BoostOpponentsEffect`: "<filter> creatures your opponents control get +P/+T."
//! Three-argument calls are handled in `transpile.py`; this covers the four-argument `Duration.WhileOnBattlefield`
//! overload with a `FilterCreaturePermanent` (Hot Pursuit (Star Wars)).

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::continuous("BoostOpponentsEffect", affects, Layer::ModifyPt(delta))
        .args(&["int", "int", "one_of:Duration.WhileOnBattlefield", "filter"])];

fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    if !cx.opponent(game.obj(id).controller) {
        return false;
    }
    if cx.filters.is_empty() {
        game.has_type(id, CardType::Creature)
    } else {
        cx.matches(game, 0, id)
    }
}

fn delta(_game: &Game, cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    (cx.arg_int(0).unwrap_or(0), cx.arg_int(1).unwrap_or(0))
}
