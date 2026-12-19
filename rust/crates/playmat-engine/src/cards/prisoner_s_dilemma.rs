//! Prisoner's Dilemma: "Each opponent secretly chooses silence or snitch, then the choices are revealed. If each
//! opponent chose silence, Prisoner's Dilemma deals 4 damage to each of them. If each opponent chose snitch,
//! Prisoner's Dilemma deals 8 damage to each of them. Otherwise, Prisoner's Dilemma deals 12 damage to each opponent
//! who chose silence."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PrisonersDilemma.PrisonersDilemmaEffect", apply)];

/// Prompts each opponent to choose silence (yes) or snitch (no), logs the choices, and deals damage accordingly.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut silence = Vec::new();
    let mut snitch = Vec::new();
    for opp in game.opponents_of(cx.controller()) {
        if choose_use(game, d, opp, "Choose silence or snitch")? {
            silence.push(opp);
        } else {
            snitch.push(opp);
        }
    }
    if log::kept(game) {
        for &p in &snitch {
            let line = format!("{} chose snitch", log::seat_name(p));
            log::inform(game, line);
        }
        for &p in &silence {
            let line = format!("{} chose silence", log::seat_name(p));
            log::inform(game, line);
        }
    }
    let src = cx.source_id();
    if snitch.is_empty() {
        for p in silence {
            deal_damage(game, src, Target::Player(p), 4, false);
        }
    } else if silence.is_empty() {
        for p in snitch {
            deal_damage(game, src, Target::Player(p), 8, false);
        }
    } else {
        for p in silence {
            deal_damage(game, src, Target::Player(p), 12, false);
        }
    }
    Some(())
}
