//! Vaporous Djinn: "At the beginning of your upkeep, Vaporous Djinn phases out unless you pay {U}{U}."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::effect("VaporousDjinn.VaporousDjinnEffect", apply)];

/// Prompts the controller to pay {U}{U}; otherwise phases Vaporous Djinn out.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let msg = "Pay {U}{U} to prevent this permanent from phasing out?";
    let cost = ManaCost { colored: [0, 2, 0, 0, 0], text: "{U}{U}".into(), ..ManaCost::default() };
    if !(choose_use(game, d, you, msg)? && pay_mana(game, d, you, &cost)) {
        phase_out(game, src);
    }
    Some(())
}
