//! Sting, the Glinting Dagger: "Equipped creature has first strike as long as it's blocking or blocked by a
//! Goblin or Orc." (`StingTheGlintingDaggerCondition`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition(
    "StingTheGlintingDagger.StingTheGlintingDaggerCondition",
    blocking_or_blocked_by_goblin_or_orc,
)];

fn is_goblin_or_orc(game: &Game, id: ObjId) -> bool {
    game.has_type(id, CardType::Creature) && (game.has_subtype(id, "Goblin") || game.has_subtype(id, "Orc"))
}

fn blocking_or_blocked_by_goblin_or_orc(game: &Game, _you: Seat, source: ObjId) -> bool {
    let Some(eq) = game.attached(source) else { return false };
    let o = game.obj(eq);
    if o.zone != Zone::Battlefield {
        return false;
    }
    if o.blocking.iter().any(|&att| is_goblin_or_orc(game, att)) {
        return true;
    }
    if o.attacking.is_some() || o.attacking_pw.is_some() {
        return game
            .battlefield
            .iter()
            .any(|&b| game.obj(b).blocking.contains(&eq) && is_goblin_or_orc(game, b));
    }
    false
}
