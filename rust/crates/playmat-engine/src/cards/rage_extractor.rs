//! Rage Extractor: "Whenever you cast a spell with {p} in its mana cost, Rage Extractor deals damage equal to that
//! spell's mana value to any target."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::predicate("RageExtractor.RageExtractorPredicate", has_phyrexian_mana),
    Handler::value("RageExtractor.RageExtractorValue", spell_mv),
];

/// Matches spells whose mana cost includes at least one Phyrexian mana symbol.
fn has_phyrexian_mana(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let cost = &game.obj(id).def.cost;
    cost.phyrexian.iter().any(|&n| n > 0) || !cost.hybrid_phyrexian.is_empty()
}

/// Returns the triggering spell's mana value.
fn spell_mv(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.resolving_item
        .as_ref()
        .and_then(|r| r.cast_spell)
        .map_or(0, |s| game.obj(s).def.mana_value() as i32)
}
