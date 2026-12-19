//! Door to Nothingness: "{W}{W}{U}{U}{B}{B}{R}{R}{G}{G}, {T}, Sacrifice this artifact: Target player loses the game."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DoorToNothingness.DoorToNothingnessEffect", apply)];

/// Causes target player to lose the game unless they cannot lose.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0) else {
        return Some(());
    };
    if game.player(p).lost || game.player(p).won || game.over || cant_lose_or_win(game, p, false) {
        return Some(());
    }
    game.player_mut(p).lost = true;
    if log::kept(game) {
        let line = format!("{} has lost the game", log::player(p));
        log::inform(game, line);
    }
    Some(())
}
