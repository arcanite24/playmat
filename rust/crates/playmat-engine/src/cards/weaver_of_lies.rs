//! Weaver of Lies: "When Weaver of Lies is turned face up, turn any number of target creatures with morph abilities
//! other than Weaver of Lies face down."

use super::*;
use crate::card::FaceDown;

pub const HANDLERS: &[Handler] = &[Handler::effect("WeaverOfLies.WeaverOfLiesEffect", apply)];

/// Turns each targeted creature still on the battlefield face down as a 2/2 colorless creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    for id in cx.objs(0) {
        if game.obj(id).zone != Zone::Battlefield || game.obj(id).face_down {
            continue;
        }
        let full = game.obj(id).def.clone();
        let def = full.face_down(FaceDown::Morph);
        let o = game.obj_mut(id);
        if o.face_up.is_none() {
            o.face_up = Some(full);
        }
        o.face_down = true;
        o.face_down_as = None;
        o.def = Arc::new(def);
    }
    Some(())
}
