//! Sokka, Swordmaster: "Vigilance. Equipment spells you cast cost {1} less to cast for each Ally you control. At the
//! beginning of combat on your turn, attach up to one target Equipment you control to Sokka."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::cost("SokkaSwordmaster.SokkaSwordmasterEffect", CostKind::Reduce, applies, reduce)];

/// Applies to Equipment spells cast by Sokka's controller while Sokka is on the battlefield.
fn applies(game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && of.ability.is_none()
        && of.seat == cx.controller
        && of.face.subtypes.iter().any(|s| s == "Equipment")
}

/// Reduces the generic mana cost by the number of Ally permanents the controller controls.
fn reduce(game: &Game, cx: &StaticCx, _of: &CostCx, cost: &mut ManaCost) {
    let allies = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            o.controller == cx.controller && !o.phased_out && game.has_subtype(id, "Ally")
        })
        .count() as u32;
    cost.generic = cost.generic.saturating_sub(allies);
}
