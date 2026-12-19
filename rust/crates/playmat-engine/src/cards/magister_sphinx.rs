//! Magister Sphinx: "When Magister Sphinx enters, target player's life total becomes 10."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MagisterSphinx.MagisterSphinxEffect", apply)];

/// Sets the targeted player's life total to 10 (gaining or losing the difference).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0) else {
        return Some(());
    };
    super::set_player_life_source_effect::set_life(game, p, 10);
    Some(())
}
