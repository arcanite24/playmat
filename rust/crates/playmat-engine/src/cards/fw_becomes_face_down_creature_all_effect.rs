//! `BecomesFaceDownCreatureAllEffect(FilterPermanent)`: turns all matching face-up permanents on
//! the battlefield face down as 2/2 colorless creatures (Ixidron). Implemented as `Handler::effect`
//! so `AsEntersBattlefieldAbility` executes it as the permanent enters (`rules.rs`).

use super::*;
use crate::card::FaceDown;

pub const HANDLERS: &[Handler] = &[Handler::effect(
    "BecomesFaceDownCreatureAllEffect",
    apply,
)
.args(&["filter"])];

/// Turns every non-phased-out, face-up, non-transforming permanent matching `cx.filters[0]` face
/// down as a 2/2 colorless creature with no name, subtypes, supertypes, or mana cost.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(filter) = cx.filters.first() else {
        return Some(());
    };
    let you = cx.controller();
    let src = cx.source_id();
    let targets: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out
                && !o.face_down
                && o.def.transform_back.is_none()
                && o.front.is_none()
                && game.filter_matches(filter, you, Some(src), id)
        })
        .collect();
    for id in targets {
        let o = game.obj(id);
        if o.zone != Zone::Battlefield || o.face_down {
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
