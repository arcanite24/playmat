//! Past in Flames: "Each instant and sorcery card in your graveyard gains flashback until end of turn. The flashback
//! cost is equal to its mana cost. Flashback {4}{R}."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "PastInFlames.PastInFlamesEffect",
    no_affects,
    Layer::Ability(no_abilities),
)
.on_start(grant_flashback)];

/// Captures each instant and sorcery card currently in the controller's graveyard and grants it flashback until end of
/// turn for its mana cost (matching `affectedObjectList` in Java's `init`).
fn grant_flashback(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let turn = game.turn;
    let cards: Vec<ObjId> = game
        .player(cx.controller)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| game.has_type(c, CardType::Instant) || game.has_type(c, CardType::Sorcery))
        .collect();
    for card in cards {
        let o = game.obj_mut(card);
        o.flashback_turn = Some(turn);
        o.flashback_free = false;
    }
    Some(Vec::new())
}

fn no_affects(_: &Game, _: &StaticCx, _: ObjId) -> bool {
    false
}

fn no_abilities(_: &Game, _: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    Vec::new()
}
