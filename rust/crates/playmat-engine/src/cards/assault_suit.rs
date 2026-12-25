//! Assault Suit: "Equipped creature gets +2/+2, has haste, can't attack you or planeswalkers you control, and can't
//! be sacrificed.
//! At the beginning of each opponent's upkeep, you may have that player gain control of equipped creature until end
//! of turn. If you do, untap it.
//! Equip {3}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AssaultSuit.AssaultSuitGainControlEffect", apply)];

/// Optionally gives the active opponent control of the equipped creature until end of turn, untapping it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(active) = game.active else { return Some(()) };
    if active == cx.controller() {
        return Some(());
    }
    let Some(equipped) = game.attached(cx.source_id()) else {
        return Some(());
    };
    if game.obj(equipped).zone != Zone::Battlefield {
        return Some(());
    }
    let name = game.obj(equipped).name().to_string();
    let msg = format!("Have {} gain control of {name}?", log::player(active));
    if !choose_use(game, d, cx.controller(), &msg)? {
        return Some(());
    }
    untap_permanent(game, equipped);
    let before = game.obj(equipped).controller;
    let zcc = game.obj(equipped).zcc;
    game.control_changes.push(crate::state::ControlChange {
        target: equipped,
        zcc,
        to: active,
        before,
        until: crate::state::ControlUntil::EndOfTurn,
    });
    if before != active {
        set_controller(game, equipped, active);
    }
    refresh_control(game);
    Some(())
}
