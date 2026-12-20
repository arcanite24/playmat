//! Linvala, Keeper of Silence: "Flying. Activated abilities of creatures your opponents control can't be activated."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::rule(
    "LinvalaKeeperOfSilence.LinvalaKeeperOfSilenceCantActivateEffect",
    Rule::CantUseActivatedAbilities(applies),
)];

/// Creatures your opponents control
fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield
        && game.has_type(id, CardType::Creature)
        && cx.opponent(game.obj(id).controller)
}
