//! Obeka, Brute Chronologist: "{T}: The player whose turn it is may end the turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ObekaBruteChronologist.ObekaBruteChronologistEffect", apply)];

/// Asks the active player whether to end the turn; if they say yes, runs `EndTurnEffect`.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(active) = game.active else {
        return Some(());
    };
    if !choose_use(game, d, active, "End the turn?")? {
        return Some(());
    }
    let end_turn: EffectDef =
        serde_json::from_value(serde_json::json!({ "class": "CardEffect", "handler": "EndTurnEffect" })).ok()?;
    cx.run(game, d, &[end_turn]);
    (!d.stopped()).then_some(())
}
