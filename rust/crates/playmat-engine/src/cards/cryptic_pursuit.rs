//! Cryptic Pursuit: "Whenever a face-down creature you control dies, exile it if it's an instant or sorcery card. You
//! may cast that card until the end of your next turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CrypticPursuit.CrypticPursuitExileAndPlayEffect", apply)];

/// Exiles the died face-down creature's card if it is an instant or sorcery card, making it castable by the
/// controller until the end of their next turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some((card, _)) = cx.item.died else { return Some(()) };
    if game.obj(card).token || game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    if !(game.obj(card).def.is(CardType::Instant) || game.obj(card).def.is(CardType::Sorcery)) {
        return Some(());
    }
    let you = cx.controller();
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    let until = if game.active == Some(you) { game.turn + game.seats() as u32 } else { game.turn + 1 };
    let o = game.obj_mut(card);
    o.exiled_with = Some(cx.source);
    o.may_play = Some((you, until));
    o.may_play_end_step = false;
    o.may_play_while = None;
    o.cast_only = true;
    Some(())
}
