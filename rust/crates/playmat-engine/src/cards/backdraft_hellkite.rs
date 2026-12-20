//! Backdraft Hellkite: "Flying. Whenever Backdraft Hellkite attacks, each instant and sorcery card in your graveyard
//! gains flashback until end of turn. The flashback cost is equal to its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "BackdraftHellkite.BackdraftHellkiteEffect",
    never,
    Layer::Ability(no_abilities),
)
.on_start(grant_flashback)];

/// Locks in instant and sorcery cards in the controller's graveyard as the trigger resolves and grants them flashback
/// for their mana cost until end of turn.
fn grant_flashback(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let turn = game.turn;
    let cards: Vec<ObjId> = game
        .player(cx.controller)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| game.has_type(c, CardType::Instant) || game.has_type(c, CardType::Sorcery))
        .collect();
    for c in cards {
        game.obj_mut(c).flashback_turn = Some(turn);
    }
    Some(Vec::new())
}

fn never(_: &Game, _: &StaticCx, _: ObjId) -> bool {
    false
}

fn no_abilities(_: &Game, _: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    Vec::new()
}
