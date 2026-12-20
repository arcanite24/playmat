//! Echoing Truth: "Return target nonland permanent and all other permanents with the same name as that permanent to
//! their owners' hands."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EchoingTruth.ReturnToHandAllNamedPermanentsEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let name = game.obj(perm).name().to_string();
    let to_hand: Vec<ObjId> = if game.obj(perm).face_down || name.is_empty() {
        if game.obj(perm).phased_out { Vec::new() } else { vec![perm] }
    } else {
        game.battlefield
            .iter()
            .copied()
            .filter(|id| {
                let o = game.obj(*id);
                !o.phased_out && !o.face_down && o.name() == name
            })
            .collect()
    };
    for p in to_hand {
        if game.obj(p).zone == Zone::Battlefield {
            game.move_to(p, Zone::Hand);
        }
    }
    Some(())
}
