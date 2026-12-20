//! Caves of Chaos Adventurer: "Whenever Caves of Chaos Adventurer attacks, exile the top card of your library. If
//! you've completed a dungeon, you may play that card this turn without paying its mana cost. Otherwise, you may play
//! that card this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CavesOfChaosAdventurer.CavesOfChaosAdventurerEffect", apply)];

/// Exiles the top card of the controller's library and makes it playable this turn, free if the controller has
/// completed a dungeon.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(&card) = game.player(you).library.first() else {
        return Some(());
    };
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        let free = !game.player(you).completed_dungeons.is_empty();
        let turn = game.turn;
        let o = game.obj_mut(card);
        o.may_play = Some((you, turn));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.may_play_if = None;
        o.play_free = free;
        o.any_mana = false;
        o.cast_only = false;
    }
    Some(())
}
