//! Acolyte of Bahamut: "Commander creatures you own have 'The first Dragon spell you cast each turn costs {2} less
//! to cast.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate(
    "AcolyteOfBahamut.AcolyteOfBahamutPredicate",
    first_dragon_spell,
)];

fn first_dragon_spell(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    game.has_subtype(id, "Dragon")
        && !game.watch.spells.iter().any(|s| s.caster == you && game.has_subtype(s.card, "Dragon"))
}
