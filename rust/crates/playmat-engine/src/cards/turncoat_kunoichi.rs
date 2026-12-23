//! Turncoat Kunoichi: "Sneak {2}{W}{B}. When this creature enters, choose target creature an opponent controls.
//! Exile that creature until this creature leaves the battlefield. If this creature's sneak cost was paid, instead
//! exile the chosen creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("SneakCondition", sneaked)];

fn sneaked(game: &Game, _you: Seat, source: ObjId) -> bool {
    game.obj(source).def.spell.costs.contains(&CostDef::ReturnAttackerToHandTargetCost)
}
