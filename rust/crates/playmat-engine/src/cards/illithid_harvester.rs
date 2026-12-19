//! Illithid Harvester: "Ceremorphosis - When this creature enters, turn any number of target tapped nontoken
//! creatures face down. They're 2/2 Horror creatures."

use super::*;
use crate::card::FaceDown;

pub const HANDLERS: &[Handler] = &[Handler::effect("IllithidHarvester.IllithidHarvesterEffect", apply)];

/// Turns each legal non-transforming face-up nontoken target permanent face down as a 2/2 colorless Horror creature.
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
        let mut def = full.face_down(FaceDown::Morph);
        def.subtypes = vec!["Horror".into()];
        def.abilities = full.abilities.iter().filter(|a| a.works_face_down()).cloned().collect();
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
