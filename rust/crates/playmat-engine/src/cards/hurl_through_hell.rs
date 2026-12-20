//! Hurl Through Hell: "Exile target creature. Until the end of your next turn, you may cast that card and you may
//! spend mana as though it were mana of any color to cast that spell."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HurlThroughHell.HurlThroughHellEffect", apply)];

/// Exiles the targeted creature and lets the controller cast it until the end of their next turn using mana of any
/// color.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let controller = cx.controller();
    let until = if game.active == Some(controller) { game.turn + game.seats() as u32 } else { game.turn + 1 };
    game.move_to(perm, Zone::Exile);
    if game.obj(perm).zone == Zone::Exile && !game.obj(perm).token {
        let o = game.obj_mut(perm);
        o.may_play = Some((controller, until));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.any_mana = true;
        o.cast_only = true;
    }
    Some(())
}
