//! Endling: "{1}: Endling gets +1/-1 or -1/+1 until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Endling.EndlingEffect", apply)];

/// Prompts the controller to choose +1/-1 or -1/+1 and boosts Endling until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let plus_power = ask_choice_bool(game, d, cx.controller(), "Give +1/-1 or -1/+1?".into(), "+1/-1", "-1/+1")?;
    let b = if plus_power { 1 } else { -1 };
    boost(game, cx.source_id(), b, -b, Duration::EndOfTurn);
    Some(())
}
