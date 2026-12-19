//! Brightling: "{W}: Brightling gains vigilance until end of turn. {W}: Brightling gains lifelink until end of turn.
//! {W}: Return Brightling to its owner's hand. {1}: Brightling gets +1/-1 or -1/+1 until end of turn."

use super::*;
use crate::card::Duration;

pub const HANDLERS: &[Handler] = &[Handler::effect("Brightling.BrightlingEffect", apply)];

/// Asks whether to give Brightling +1/-1 or -1/+1 until end of turn and applies the chosen boost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let plus_power = ask_choice_bool(
        game,
        d,
        cx.controller(),
        "Give +1/-1 or -1/+1?".into(),
        "+1/-1",
        "-1/+1",
    )?;
    let delta = if plus_power { 1 } else { -1 };
    boost(game, cx.source_id(), delta, -delta, Duration::EndOfTurn);
    Some(())
}
