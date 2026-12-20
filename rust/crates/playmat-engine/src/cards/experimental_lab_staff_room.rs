//! Experimental Lab // Staff Room: "Whenever a creature you control deals combat damage to a player, turn that
//! creature face up or put a +1/+1 counter on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ExperimentalLabStaffRoom.StaffRoomEffect", apply)];

/// If the creature is face down, offers to turn it face up; otherwise puts a +1/+1 counter on it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    if game.obj(target).face_down {
        let name = game.obj(target).name().to_string();
        if choose_use(game, d, you, &format!("Turn {name} creature face-up?"))? {
            turn_face_up_by(game, target, false, you);
            if !game.obj(target).face_down {
                return Some(());
            }
        }
    }
    put_counters(game, target, "+1/+1", 1, you);
    Some(())
}
