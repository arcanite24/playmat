//! Slicer, Hired Muscle // Slicer, High-Speed Antagonist: "At the beginning of each opponent's upkeep, you may have
//! that player gain control of Slicer until end of turn. If you do, untap Slicer, goad it, and it can't be sacrificed
//! this turn. If you don't, convert it."

use super::*;
use crate::state::{ControlChange, ControlUntil};

pub const HANDLERS: &[Handler] = &[Handler::effect(
    "SlicerHiredMuscle.SlicerHiredMuscleUpkeepEffect",
    apply,
)
.effects(&[
    r#"new GainAbilityTargetEffect(new SimpleStaticAbility(new CantBeSacrificedSourceEffect().setText("This creature can't be sacrificed")), Duration.EndOfTurn)"#,
])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let controller = game.obj(src).controller;
    let Some(new_controller) = cx.player(0).or(game.active) else { return Some(()) };
    if choose_use(game, d, controller, &item_rule(game, cx.item))? {
        let zcc = game.obj(src).zcc;
        game.control_changes.push(ControlChange {
            target: src,
            zcc,
            to: new_controller,
            before: controller,
            until: ControlUntil::EndOfTurn,
        });
        if controller != new_controller {
            set_controller(game, src, new_controller);
        }
        refresh_control(game);
        untap(game.obj_mut(src));
        game.goaded.push((src, zcc, controller));
        cx.run_on(game, d, cx.effects, vec![Target::Obj(src)]);
        if d.stopped() {
            return None;
        }
    } else {
        transform(game, src);
    }
    Some(())
}
