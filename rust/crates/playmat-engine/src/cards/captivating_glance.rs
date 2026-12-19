//! Captivating Glance: "At the beginning of your end step, clash with an opponent. If you win, gain control of
//! enchanted creature. Otherwise, that player gains control of enchanted creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CaptivatingGlance.CaptivatingGlanceEffect", apply)];

/// Clashes with an opponent; the winner (controller on win, clashed opponent otherwise) gains permanent control of the
/// enchanted creature.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let enchanted = game.attached(cx.source_id());
    let (won, opp) = do_clash(game, d, you, cx.source)?;
    if let Some(target) = enchanted {
        if game.obj(target).zone == Zone::Battlefield {
            let to = if won { you } else { opp };
            let before = game.obj(target).controller;
            let zcc = game.obj(target).zcc;
            game.control_changes.push(crate::state::ControlChange {
                target,
                zcc,
                to,
                before,
                until: crate::state::ControlUntil::Forever,
            });
            if before != to {
                set_controller(game, target, to);
            }
            refresh_control(game);
        }
    }
    Some(())
}
