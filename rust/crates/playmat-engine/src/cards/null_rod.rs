//! Null Rod: "Activated abilities of artifacts can't be activated."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::rule(
    "NullRod.NullRodCantActivateEffect",
    Rule::CantUseActivatedAbilities(is_artifact),
)];

fn is_artifact(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield && game.has_type(id, CardType::Artifact)
}
