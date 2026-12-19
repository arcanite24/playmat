//! Casey & Raph, Hotheads: "When Casey & Raph enter, choose one or both. Each mode must target a different player.
//! Target player exiles the top card of their library. Until that player's next end step, they may play that card
//! without paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CaseyAndRaphHotheads.CaseyAndRaphHotheadsEffect", apply)];

/// Exiles the top card of the targeted player's library and lets them play it without paying its mana cost until
/// their next end step.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0) else {
        return Some(());
    };
    let Some(&card) = game.player(p).library.first() else {
        return Some(());
    };
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    let seats = game.seats();
    let active = game.active.unwrap_or(p);
    let until = if active == p {
        if !matches!(game.step, Some(Step::EndTurn | Step::Cleanup)) {
            game.turn
        } else {
            game.turn + seats as u32
        }
    } else {
        let dist = ((p + seats - active) % seats) as u32;
        game.turn + dist
    };
    let o = game.obj_mut(card);
    o.may_play = Some((p, until));
    o.may_play_end_step = true;
    o.may_play_while = None;
    o.may_play_if = None;
    o.play_free = true;
    o.any_mana = false;
    o.cast_only = false;
    Some(())
}
