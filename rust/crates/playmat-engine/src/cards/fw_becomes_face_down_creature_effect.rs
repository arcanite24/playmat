//! `BecomesFaceDownCreatureEffect(Duration.Custom, FaceDownType.MANUAL)`:
//! turns the source permanent face down as a 2/2 colorless creature.
//! (Mischievous Quanar)

use super::*;
use crate::card::FaceDown;

pub const HANDLERS: &[Handler] = &[Handler::effect(
    "BecomesFaceDownCreatureEffect",
    turn_face_down,
)
.args(&[
    "one_of:Duration.Custom",
    "one_of:BecomesFaceDownCreatureEffect.FaceDownType.MANUAL",
])];

fn turn_face_down(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let o = game.obj(src);
    if o.face_down || o.token || o.def.transform_back.is_some() || o.front.is_some() {
        return Some(());
    }
    let full = o.def.clone();
    let def = full.face_down(FaceDown::Morph);
    let o = game.obj_mut(src);
    if o.face_up.is_none() {
        o.face_up = Some(full);
    }
    o.face_down = true;
    o.face_down_as = None;
    o.def = Arc::new(def);
    Some(())
}
