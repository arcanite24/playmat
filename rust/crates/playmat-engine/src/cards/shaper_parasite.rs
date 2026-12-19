//! Shaper Parasite: "Morph {2}{U}. When Shaper Parasite is turned face up, target creature gets +2/-2 or -2/+2 until
//! end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "ShaperParasite.ShaperParasiteEffect",
    is_target,
    Layer::ModifyPt(pt_mod),
)
.on_start(choose_mode)];

/// Asks whether to apply -2/+2 instead of +2/-2 as the effect resolves, storing the power delta in `cx.left`.
fn choose_mode(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let q = Query::YesNo { message: "Should the target creature get -2/+2 instead of +2/-2?".into() };
    let flip = loop {
        match ask(game, d, cx.controller, &q) {
            Answer::Bool(b) => break b,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    cx.set_left(game, if flip { -2 } else { 2 });
    Some(cx.targets.to_vec())
}

/// Matches the targeted creature while it remains the same object on the battlefield.
fn is_target(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

/// Returns (+2, -2) or (-2, +2) based on the choice recorded at resolution.
fn pt_mod(game: &Game, cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    let p = cx.left(game, 2);
    (p, -p)
}
