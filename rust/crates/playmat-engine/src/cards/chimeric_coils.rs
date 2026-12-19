//! Chimeric Coils: "{X}{1}: Chimeric Coils becomes an X/X Construct artifact creature. Sacrifice it at the beginning
//! of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "ChimericCoils.ChimericCoilsEffect",
    is_affected,
    Layer::CardType(add_types),
)
.on_start(record_x)
.and_layers(&[Layer::SetSubTypes(set_construct), Layer::SetPt(set_pt)])
.lasting()];

/// Captures the source permanent and the announced X value when the activated ability resolves.
fn record_x(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let o = game.obj(cx.source);
    if o.zone != Zone::Battlefield {
        return Some(Vec::new());
    }
    let zcc = o.zcc;
    let x = game.resolving_item.as_ref().map_or(0, |i| i.x);
    cx.set_left(game, x);
    Some(vec![(Target::Obj(cx.source), zcc)])
}

/// Applies only while Chimeric Coils remains the same permanent on the battlefield.
fn is_affected(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

/// Adds Artifact and Creature card types in Layer 4.
fn add_types(_: &Game, _: &StaticCx, _: ObjId) -> Vec<CardType> {
    vec![CardType::Artifact, CardType::Creature]
}

/// Replaces all creature subtypes with Construct while preserving non-creature subtypes.
fn set_construct(game: &Game, _cx: &StaticCx, id: ObjId) -> Option<Vec<String>> {
    let mut out: Vec<String> = game
        .obj(id)
        .def
        .subtypes
        .iter()
        .filter(|s| crate::card::NON_CREATURE_TYPES.contains(&s.as_str()))
        .cloned()
        .collect();
    if !out.iter().any(|s| s == "Construct") {
        out.push("Construct".into());
    }
    Some(out)
}

/// Sets base power and toughness to X/X in Layer 7b.
fn set_pt(game: &Game, cx: &StaticCx, _: ObjId) -> (i32, i32) {
    let x = cx.left(game, 0);
    (x, x)
}
