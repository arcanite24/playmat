//! Stardew Valley: "{3}, {T}: Choose target permanent you control. Draw a card, then another player of your choice may
//! gain control of that permanent. Activate only as a sorcery."

use super::*;
use crate::state::{ControlChange, ControlUntil};

pub const HANDLERS: &[Handler] = &[Handler::effect("StardewValley.StardewValleyEffect", apply)];

/// Chooses another player (not targeted), draws a card, then asks that player whether to gain control of the target
/// permanent permanently.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(perm) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let others: Vec<Seat> = (1..game.seats())
        .map(|k| (you + k) % game.seats())
        .filter(|&p| !game.player(p).lost)
        .collect();
    if others.is_empty() {
        return Some(());
    }
    let chosen = loop {
        match ask(game, d, you, &Query::Target { players: others.clone(), objs: Vec::new(), required: true }) {
            Answer::Player(p) if others.contains(&p) => break p,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    draw(game, you, 1);
    let message = format!("Gain control of {}?", log::object(game, perm));
    if choose_use(game, d, chosen, &message)? && game.obj(perm).zone == Zone::Battlefield {
        let before = game.obj(perm).controller;
        let zcc = game.obj(perm).zcc;
        game.control_changes.push(ControlChange {
            target: perm,
            zcc,
            to: chosen,
            before,
            until: ControlUntil::Forever,
        });
        if before != chosen {
            set_controller(game, perm, chosen);
        }
        refresh_control(game);
    }
    Some(())
}
