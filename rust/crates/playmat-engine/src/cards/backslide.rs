//! Backslide: "Turn target creature with a morph ability face down. Cycling {U}"

use super::*;
use crate::card::FaceDown;

pub const HANDLERS: &[Handler] = &[Handler::effect("Backslide.BackslideEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    let o = game.obj(target);
    if o.zone != Zone::Battlefield || o.face_down || o.token || o.def.transform_back.is_some() || o.front.is_some() {
        return Some(());
    }
    let full = o.def.clone();
    let def = full.face_down(FaceDown::Morph);
    let o = game.obj_mut(target);
    if o.face_up.is_none() {
        o.face_up = Some(full);
    }
    o.face_down = true;
    o.face_down_as = None;
    o.def = Arc::new(def);
    Some(())
}
