//! Nivix, Aerie of the Firemind: "{2}{U}{R}, {T}: Exile the top card of your library. Until your next turn, you may
//! cast that card if it's an instant or sorcery card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NivixAerieOfTheFiremind.NivixAerieOfTheFiremindEffect", apply)];

/// Exiles the top card of the controller's library; if it is an instant or sorcery card, grants permission to cast it
/// until the controller's next turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = game.player(you).library.first().copied() else {
        return Some(());
    };
    let (src, zcc) = cx.source;
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        game.obj_mut(card).exiled_with = Some((src, zcc));
        if game.has_type(card, CardType::Instant) || game.has_type(card, CardType::Sorcery) {
            let until = if game.active == Some(you) {
                game.turn + game.seats() as u32
            } else {
                game.turn + 1
            };
            let o = game.obj_mut(card);
            o.may_play = Some((you, until));
            o.may_play_end_step = false;
            o.may_play_while = None;
            o.cast_only = true;
        }
    }
    Some(())
}
