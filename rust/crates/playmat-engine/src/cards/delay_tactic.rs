//! Delay Tactic: "Creatures target opponent controls don't untap during their next untap step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DelayTactic.DelayTacticEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else {
        return Some(());
    };
    let turn = game.turn;
    game.dont_untap_next.push((target_player, "you".into(), Filter::creatures(), cx.source_id(), turn));
    Some(())
}
