//! Song of Serenity: "Creatures that are enchanted can't attack or block."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "SongOfSerenity.SongOfSerenityRestrictionEffect",
    enchanted_creature,
    &[Restrict::CantAttack(always_attack), Restrict::CantBlock(always_block)],
)];

fn enchanted_creature(game: &Game, _cx: &StaticCx, id: ObjId) -> bool {
    game.has_type(id, CardType::Creature) && game.attachments(id).any(|a| game.has_subtype(a, "Aura"))
}

fn always_attack(_game: &Game, _cx: &StaticCx, _attacker: ObjId) -> bool {
    true
}

fn always_block(_game: &Game, _cx: &StaticCx, _blocker: ObjId, _attacker: ObjId) -> bool {
    true
}
