//! Dragonsoul Knight: "First strike. {W}{U}{B}{R}{G}: Until end of turn, Dragonsoul Knight becomes a Dragon, gets
//! +5/+3, and gains flying and trample."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "DragonsoulKnight.DragonsoulKnightEffect",
    is_source,
    Layer::SetSubTypes(set_dragon_subtype),
)
.on_start(record_source)];

/// Captures the source permanent's identity and zone-change count when the effect resolves.
fn record_source(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let o = game.obj(cx.source);
    if o.zone == Zone::Battlefield {
        Some(vec![(Target::Obj(cx.source), o.zcc)])
    } else {
        Some(Vec::new())
    }
}

/// Applies only while Dragonsoul Knight remains the same permanent on the battlefield.
fn is_source(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

/// Replaces all creature subtypes with Dragon while keeping non-creature subtypes.
fn set_dragon_subtype(game: &Game, _cx: &StaticCx, id: ObjId) -> Option<Vec<String>> {
    let mut out: Vec<String> = game
        .obj(id)
        .def
        .subtypes
        .iter()
        .filter(|s| crate::card::NON_CREATURE_TYPES.contains(&s.as_str()))
        .cloned()
        .collect();
    if !out.iter().any(|s| s == "Dragon") {
        out.push("Dragon".into());
    }
    Some(out)
}
