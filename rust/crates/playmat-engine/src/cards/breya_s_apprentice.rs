//! Breya's Apprentice: "When Breya's Apprentice enters, create a 1/1 colorless Thopter artifact creature token with
//! flying. {T}, Sacrifice an artifact: Choose one - Exile the top card of your library. Until the end of your next
//! turn, you may play that card. - Target creature gets +2/+0 until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BreyasApprentice.BreyasApprenticeEffect", apply)];

/// Exiles the top card of your library linked to Breya's Apprentice and allows you to play it until the end of your
/// next turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let card = *game.player(you).library.first()?;
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    let until = if game.active == Some(you) {
        game.turn + game.seats() as u32
    } else {
        game.turn + 1
    };
    let o = game.obj_mut(card);
    o.exiled_with = Some(cx.source);
    o.may_play = Some((you, until));
    o.may_play_end_step = false;
    o.may_play_while = None;
    o.cast_only = false;
    Some(())
}
