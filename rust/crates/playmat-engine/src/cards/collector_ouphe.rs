//! Collector Ouphe: "Activated abilities of artifacts can't be activated."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("CollectorOuphe.CollectorOupheEffect", Rule::CantUseActivatedAbilities(is_artifact))];

/// Any artifact permanent on the battlefield cannot have its activated abilities (including mana abilities) activated.
fn is_artifact(game: &Game, _cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield && game.has_type(id, CardType::Artifact)
}
