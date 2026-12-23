//! Gandalf, Party Guest: "At the beginning of combat on your turn, you may cast an instant or
//! sorcery spell with mana value X or less from your hand without paying its mana cost, where X is
//! twice the number of legendary Wizards you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("GandalfPartyGuest.GandalfPartyGuestPredicate", pred)];

fn pred(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let wizards = game
        .battlefield
        .iter()
        .filter(|&&p| {
            let o = game.obj(p);
            o.controller == you
                && o.def.supertypes.iter().any(|s| s == "LEGENDARY")
                && game.has_subtype(p, "Wizard")
        })
        .count() as u32;
    game.obj(id).def.mana_value() <= 2 * wizards
}
