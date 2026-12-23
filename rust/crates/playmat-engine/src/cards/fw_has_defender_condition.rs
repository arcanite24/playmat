//! `HasDefenderCondition`: the source permanent has defender.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("HasDefenderCondition", check)];

fn check(game: &Game, _you: Seat, source: ObjId) -> bool {
    game.obj(source).zone == Zone::Battlefield
        && game.has_ability(source, &AbilityDef::DefenderAbility)
}
