//! Rain of Riches: "The first spell you cast each turn that mana from a Treasure was spent to cast has cascade."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::predicate("RainOfRiches.RainOfRichesPredicate", first_treasure_spell)];

fn first_treasure_spell(game: &Game, you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    if let Some(src) = source {
        if game.obj(src).controller != you {
            return false;
        }
    }
    let o = game.obj(id);
    if o.zone != Zone::Stack || o.controller != you || o.treasure_spent == 0 {
        return false;
    }
    match game.watch.spells.iter().find(|s| s.caster == you && game.obj(s.card).treasure_spent > 0) {
        Some(first) => first.card == id,
        None => true,
    }
}
