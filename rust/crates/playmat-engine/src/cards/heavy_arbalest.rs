//! Heavy Arbalest: "Equipped creature doesn't untap during its controller's untap step. Equipped creature has
//! '{T}: This creature deals 2 damage to any target.' Equip {4}."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("HeavyArbalest.HeavyArbalestEffect", Rule::CantUntap(equipped_in_untap))];

/// `UNTAP` of the equipped creature during its controller's untap step
fn equipped_in_untap(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.step == Some(Step::Untap)
        && game.active == Some(game.obj(id).controller)
        && game.attached(cx.source) == Some(id)
}
