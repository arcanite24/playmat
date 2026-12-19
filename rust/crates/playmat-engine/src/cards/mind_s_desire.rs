//! Mind's Desire: "Shuffle your library. Then exile the top card of your library. Until end of turn, you may play
//! that card without paying its mana cost. Storm"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MindsDesire.MindsDesireEffect", apply)];

/// Shuffles your library, then exiles its top card and allows you to play it without paying its mana cost until end
/// of turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    let Some(card) = game.player(you).library.first().copied() else {
        return Some(());
    };
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        let turn = game.turn;
        let o = game.obj_mut(card);
        o.may_play = Some((you, turn));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.play_free = true;
        o.cast_only = false;
        o.any_mana = false;
        o.exiled_face_down = false;
    }
    Some(())
}
