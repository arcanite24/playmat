//! Ageless Sentinels: "Defender. Flying. When Ageless Sentinels blocks, it becomes a Bird Giant, and it loses
//! defender."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "AgelessSentinels.AgelessSentinelsEffect",
    is_this,
    Layer::SetSubTypes(bird_giant),
)
.on_start(capture_source)
.lasting()];

/// Captures the source permanent and its zone-change count while it remains on the battlefield.
fn capture_source(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return Some(Vec::new());
    }
    let zcc = game.obj(cx.source).zcc;
    Some(vec![(Target::Obj(cx.source), zcc)])
}

/// Applies only while the source remains the same permanent on the battlefield.
fn is_this(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield && cx.target_obj(game, 0) == Some(id)
}

/// Replaces all creature subtypes with Bird and Giant while preserving non-creature subtypes.
fn bird_giant(game: &Game, _cx: &StaticCx, id: ObjId) -> Option<Vec<String>> {
    let mut out: Vec<String> = game
        .obj(id)
        .def
        .subtypes
        .iter()
        .filter(|s| crate::card::NON_CREATURE_TYPES.contains(&s.as_str()))
        .cloned()
        .collect();
    for st in ["Bird", "Giant"] {
        if !out.iter().any(|s| s == st) {
            out.push(st.into());
        }
    }
    Some(out)
}
