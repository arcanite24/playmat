//! Bill Ferny, Bree Swindler: "Whenever Bill Ferny, Bree Swindler becomes blocked, choose one:
//! - Create a Treasure token.
//! - Target opponent gains control of target Horse you control. If they do, remove Bill Ferny from combat and create
//!   three Treasure tokens."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("BillFernyBreeSwindler.BillFernyEffect", apply).tokens(&["TreasureToken"])];

/// Gives control of target Horse to target opponent; if control changes to that opponent, removes Bill Ferny from
/// combat and creates three Treasure tokens.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else { return Some(()) };
    let Some(horse) = cx.obj(1) else { return Some(()) };
    if game.obj(horse).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(horse).zcc;
    let now = game.obj(horse).controller;
    game.control_changes.push(crate::state::ControlChange {
        target: horse,
        zcc,
        to: opp,
        before: now,
        until: crate::state::ControlUntil::Forever,
    });
    if now != opp {
        set_controller(game, horse, opp);
    }
    refresh_control(game);
    if game.obj(horse).controller != opp {
        return Some(());
    }
    if cx.source_on_battlefield(game) {
        remove_from_combat(game, cx.source_id());
    }
    if let Some(token) = cx.tokens.first() {
        cx.create_tokens(game, d, token, 3);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
