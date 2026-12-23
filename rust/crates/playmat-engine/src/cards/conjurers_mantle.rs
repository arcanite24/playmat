//! Conjurer's Mantle: "Equipped creature gets +1/+1 and has vigilance. Whenever equipped creature attacks, look at
//! the top six cards of your library. You may reveal a card that shares a creature type with that creature from among
//! them and put it into your hand. Put the rest on the bottom of your library in a random order. Equip {1}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate(
    "ConjurersMantle.ConjurersMantlePredicate",
    shares_creature_type,
)];

fn shares_creature_type(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else {
        return false;
    };
    let Some(equipped) = game.attached(src) else {
        return false;
    };
    let kinds = |o: ObjId| game.has_type(o, CardType::Creature) || game.has_type(o, CardType::Kindred);
    if !kinds(equipped) || !kinds(id) {
        return false;
    }
    let all = |o: ObjId| game.obj(o).def.all_creature_types && game.obj(o).creature_types.is_none();
    let types = |o: ObjId| -> Vec<String> {
        let obj = game.obj(o);
        let own = obj.creature_types.clone().unwrap_or_else(|| obj.def.subtypes.clone());
        own.iter()
            .map(String::as_str)
            .chain(game.added_subtypes(o))
            .filter(|t| !crate::card::NON_CREATURE_TYPES.contains(t))
            .map(str::to_string)
            .collect()
    };
    let (ta, tb) = (types(equipped), types(id));
    let any_a = all(equipped) || !ta.is_empty();
    let any_b = all(id) || !tb.is_empty();
    if !any_a || !any_b {
        return false;
    }
    all(equipped) || all(id) || ta.iter().any(|t| game.has_subtype(id, t))
}
