//! Domineering Will: "Target player gains control of up to three target nonattacking creatures until end of turn.
//! Untap those creatures. They block this turn if able."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DomineeringWill.DomineeringWillEffect", apply)
    .effects(&["new BlocksIfAbleTargetEffect(Duration.EndOfTurn)"])];

/// Target player gains control of the second target group's creatures until end of turn, untaps them, and gives them
/// blocks-if-able until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let creatures = cx.objs(1);
    let mut still_there = Vec::new();
    for o in &creatures {
        if game.obj(*o).zone != Zone::Battlefield {
            continue;
        }
        let before = game.obj(*o).controller;
        let zcc = game.obj(*o).zcc;
        game.control_changes.push(crate::state::ControlChange {
            target: *o,
            zcc,
            to: target_player,
            before,
            until: crate::state::ControlUntil::EndOfTurn,
        });
        if before != target_player {
            set_controller(game, *o, target_player);
        }
        still_there.push(*o);
    }
    refresh_control(game);
    for o in &still_there {
        if game.obj(*o).zone == Zone::Battlefield {
            untap_permanent(game, *o);
        }
    }
    let targets: Vec<Target> = still_there.into_iter().map(Target::Obj).collect();
    if !targets.is_empty() {
        cx.run_on(game, d, &cx.effects[..1], targets);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
