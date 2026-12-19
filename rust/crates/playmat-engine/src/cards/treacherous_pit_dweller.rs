//! Treacherous Pit-Dweller: "Undying. When Treacherous Pit-Dweller enters the battlefield from a graveyard, target
//! opponent gains control of it."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("TreacherousPitDweller.TreacherousPitDwellerEffect", give_control)];

/// Gives control of Treacherous Pit-Dweller permanently to the targeted opponent while it remains the same permanent.
fn give_control(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_opponent) = cx.player(0) else { return Some(()) };
    if game.player(target_opponent).lost || !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    let before = game.obj(src).controller;
    let zcc = game.obj(src).zcc;
    game.control_changes.push(crate::state::ControlChange {
        target: src,
        zcc,
        to: target_opponent,
        before,
        until: crate::state::ControlUntil::Forever,
    });
    if before != target_opponent {
        set_controller(game, src, target_opponent);
    }
    refresh_control(game);
    Some(())
}
