//! Pardic Miner: "Sacrifice Pardic Miner: Target player can't play lands this turn."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("PardicMiner.PardicMinerEffect", Rule::CantPlayLands(target_player))];

fn target_player(_: &Game, cx: &StaticCx, seat: Seat) -> bool {
    cx.target_player(0) == Some(seat)
}
