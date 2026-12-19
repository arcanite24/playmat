//! Sith Evoker: "{T}, {B}, Sacrifice a creature: You gain life equal to that creature's power or toughness."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SithEvoker.SithEvokerEffect", apply)];

const POWER_CHOICE: &str = "Gain life equal to creature's power";
const TOUGHNESS_CHOICE: &str = "Gain life equal to creature's toughness";

/// Prompts the controller to choose power or toughness, then gains life equal to the sacrificed creature's stat.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let choices = vec![POWER_CHOICE.to_string(), TOUGHNESS_CHOICE.to_string()];
    let q = Query::Choice { message: "Choose mode".into(), choices };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) if t == POWER_CHOICE || t == TOUGHNESS_CHOICE => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if cx.item.sacrificed.is_empty() {
        return Some(());
    }
    let amount = if chosen == POWER_CHOICE { cx.item.sacrificed_stats[0] } else { cx.item.sacrificed_stats[1] };
    gain_life(game, you, amount);
    Some(())
}
