//! Heat Wave: "Cumulative upkeep {R}. Blue creatures can't block creatures you control. Nonblue creatures can't block
//! creatures you control unless their controller pays 1 life for each blocking creature they control."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::restriction(
        "HeatWave.HeatWaveEffect1",
        always_true,
        &[Restrict::CantBlock(blue_cant_block_yours)],
    ),
    Handler::rule("HeatWave.HeatWaveEffect2", Rule::BlockTax(nonblue_block_tax)),
];

fn always_true(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}

/// Blue creatures can't block creatures controlled by Heat Wave's controller.
fn blue_cant_block_yours(game: &Game, cx: &StaticCx, blocker: ObjId, attacker: ObjId) -> bool {
    game.obj(attacker).controller == cx.controller && game.colors(blocker).contains(&Color::U)
}

/// Nonblue creatures can't block creatures you control unless their controller pays 1 life each.
fn nonblue_block_tax(
    game: &Game,
    cx: &StaticCx,
    blocker: ObjId,
    attacker: Option<ObjId>,
) -> Option<AttackBlockTax> {
    let atk = attacker?;
    if game.obj(atk).controller != cx.controller || game.colors(blocker).contains(&Color::U) {
        return None;
    }
    Some(AttackBlockTax::Life(1))
}
