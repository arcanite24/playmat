//! `SetPlayerLifeTargetEffect(amount)`: "Target player's life total becomes N" (Blessed Wind).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SetPlayerLifeTargetEffect", apply).args(&["int_or_amount"])];

/// Sets the targeted player's life total via a gain or loss of the difference (rule 118.5).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0) else { return Some(()) };
    let Some(to) = cx.arg_int(0).or_else(|| cx.arg_amount(game, 0)) else { return Some(()) };
    super::set_player_life_source_effect::set_life(game, p, to);
    Some(())
}
