//! Displaced Dinosaurs: "As a historic permanent you control enters, it becomes a 7/7 Dinosaur creature in addition
//! to its other types. (Artifacts, legendaries, and Sagas are historic.)"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "DisplacedDinosaurs.DisplacedDinosaursEntersBattlefieldEffect",
    &[EventType::EntersBattlefield],
    applies,
    replace,
)];

fn is_historic(game: &Game, id: ObjId) -> bool {
    game.has_type(id, CardType::Artifact)
        || game.has_supertype(id, "LEGENDARY")
        || game.has_subtype(id, "Saga")
}

/// Another historic permanent entering under your control.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(id) = ev.target else { return false };
    id != cx.source && ev.player == cx.controller && is_historic(game, id)
}

/// Makes the entering permanent a 7/7 Dinosaur creature in addition to its other types while it remains on the
/// battlefield.
fn replace(game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(id) = ev.target else { return false };
    let at = game.timestamp();
    let zcc = {
        let old = game.obj(id).def.clone();
        let mut def = (*old).clone();
        if !def.types.contains(&CardType::Creature) {
            def.types.push(CardType::Creature);
        }
        let ob = game.obj_mut(id);
        if ob.printed_def.is_none() {
            ob.printed_def = Some(ob.until_end_of_turn_def.clone().unwrap_or(old));
        }
        ob.def = Arc::new(def);
        ob.base_pt = Some((7, 7));
        ob.base_pt_at = at;
        ob.zcc
    };
    if !game.has_subtype(id, "Dinosaur") {
        game.subtypes_while_there.push((id, zcc, "Dinosaur".into()));
    }
    false
}
