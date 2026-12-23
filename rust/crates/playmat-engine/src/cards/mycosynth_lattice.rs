//! Mycosynth Lattice: "All permanents are artifacts in addition to their other types. All cards that aren't on the
//! battlefield, spells, and permanents are colorless. Players may spend mana as though it were mana of any color."

use super::*;
use crate::card::CardType;

pub const HANDLERS: &[Handler] = &[
    Handler::continuous(
        "MycosynthLattice.PermanentsAreArtifactsEffect",
        is_battlefield_perm,
        Layer::CardType(add_artifact),
    ),
    Handler::continuous(
        "MycosynthLattice.EverythingIsColorlessEffect",
        is_any_object,
        Layer::Color(colorless),
    ),
    Handler::as_though(
        "MycosynthLattice.ManaCanBeSpentAsAnyColorEffect",
        AsThough::SpendManaAsAnyColor(any_player),
    ),
];

fn is_battlefield_perm(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield && game.obj(id).zone == Zone::Battlefield
}

fn add_artifact(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<CardType> {
    vec![CardType::Artifact]
}

fn is_any_object(game: &Game, cx: &StaticCx, _id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
}

fn colorless(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Option<(Vec<Color>, bool)> {
    Some((Vec::new(), true))
}

fn any_player(game: &Game, cx: &StaticCx, _seat: Seat, _id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
}
