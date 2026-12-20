//! Master of the Veil: "Morph {2}{U}. When Master of the Veil is turned face up, you may turn target creature with
//! a morph ability face down."

use super::*;
use crate::card::FaceDown;

pub const HANDLERS: &[Handler] = &[Handler::effect("MasterOfTheVeil.MasterOfTheVeilEffect", apply)];

/// Turns each legal face-up non-token non-transforming target creature face down as a 2/2 colorless creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    for id in cx.objs(0) {
        let o = game.obj(id);
        if o.zone != Zone::Battlefield
            || o.face_down
            || o.token
            || o.def.transform_back.is_some()
            || o.front.is_some()
        {
            continue;
        }
        let full = o.def.clone();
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
