//! Sandstone Oracle: "When Sandstone Oracle enters, choose an opponent. If that player has more cards in hand than you,
//! draw cards equal to the difference."

use super::*;
use crate::card::TargetDef;

pub const HANDLERS: &[Handler] = &[Handler::effect("SandstoneOracle.SandstoneOracleEffect", apply)];

/// Chooses an opponent (not targeting); if they have more cards in hand than the controller, draws the difference.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let prev = game.choosing_player;
    game.choosing_player = true;
    let chosen = if target_possible(game, you, &TargetDef::TargetOpponent, Some(src)) {
        choose_target(game, d, you, &TargetDef::TargetOpponent, Some(src), "", false)
    } else {
        Some(Vec::new())
    };
    game.choosing_player = prev;
    let chosen = chosen?;
    let Some(Target::Player(opponent)) = chosen.first().copied() else {
        return Some(());
    };
    if log::kept(game) {
        let line = format!("{}: {} has chosen {}", log::object(game, src), log::player(you), log::player(opponent));
        log::inform(game, line);
    }
    let diff = game.player(opponent).hand.len() as i32 - game.player(you).hand.len() as i32;
    if diff > 0 {
        draw(game, you, diff as usize);
    }
    Some(())
}
