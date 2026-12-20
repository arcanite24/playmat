//! Sheltering Prayers: "Basic lands each player controls have shroud as long as that player controls three or fewer
//! lands."

use super::*;
use crate::card::AbilityDef;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "ShelteringPrayers.ShelteringPrayersEffect",
    protected_basic_land,
    Layer::Ability(shroud),
)];

/// Matches basic lands controlled by a player who controls three or fewer lands.
fn protected_basic_land(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    if game.obj(cx.source).zone != Zone::Battlefield || game.obj(id).zone != Zone::Battlefield {
        return false;
    }
    if !game.has_type(id, CardType::Land) || !game.has_supertype(id, "BASIC") {
        return false;
    }
    let ctrl = game.obj(id).controller;
    let land_count = game
        .battlefield
        .iter()
        .filter(|&&p| game.obj(p).controller == ctrl && game.has_type(p, CardType::Land))
        .count();
    land_count <= 3
}

/// Grants shroud (layer 6).
fn shroud(_: &Game, _: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    vec![AbilityDef::ShroudAbility]
}
