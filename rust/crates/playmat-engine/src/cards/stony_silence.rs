//! Stony Silence: "Activated abilities of artifacts can't be activated."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::rule(
    "StonySilence.StonySilenceCantActivateEffect",
    Rule::CantUseActivatedAbilities(is_artifact),
)];

/// Disables all activated abilities (including mana abilities) of artifacts on the battlefield.
fn is_artifact(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(id).zone == Zone::Battlefield
        && game.has_type(id, CardType::Artifact)
}
