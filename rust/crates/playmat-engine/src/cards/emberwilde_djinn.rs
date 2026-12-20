//! Emberwilde Djinn: "At the beginning of each player's upkeep, that player may pay {R}{R} or 2 life. If they do, they
//! gain control of Emberwilde Djinn."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::effect("EmberwildeDjinn.EmberwildeDjinnEffect", apply)];

/// Offers the active player the option to pay {R}{R} or 2 life to permanently gain control of Emberwilde Djinn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(active) = cx.player(0).or(game.active) else { return Some(()) };
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    let message = format!("Gain control of {}?", game.obj(src).name());
    if !choose_use(game, d, active, &message)? {
        return Some(());
    }
    let Ok(rr) = ManaCost::parse("{R}{R}") else { return Some(()) };
    let can_life = game.player(active).life >= 2;
    let pay_mana_choice = if can_life {
        ask_choice_bool(game, d, active, "{R}{R} or pay 2 life?".into(), "{R}{R}", "Pay 2 life")?
    } else {
        true
    };
    let paid = if pay_mana_choice {
        pay_mana(game, d, active, &rr)
    } else {
        lose_life(game, active, 2);
        true
    };
    if d.stopped() {
        return None;
    }
    if paid && cx.source_on_battlefield(game) {
        let before = game.obj(src).controller;
        let zcc = game.obj(src).zcc;
        game.control_changes.push(crate::state::ControlChange {
            target: src,
            zcc,
            to: active,
            before,
            until: crate::state::ControlUntil::Forever,
        });
        if before != active {
            set_controller(game, src, active);
        }
        refresh_control(game);
    }
    Some(())
}
