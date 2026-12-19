//! Dwarven Armorer: "{R}, {T}, Discard a card: Put a +0/+1 counter or a +1/+0 counter on target creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DwarvenArmorer.DwarvenArmorerEffect", apply)];

const CHOICES: [&str; 2] = ["+0/+1", "+1/+0"];

/// Prompts the controller to choose a +0/+1 or +1/+0 counter and places it on the targeted creature.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let q = Query::Choice {
        message: "Choose type of counter to add".into(),
        choices: CHOICES.iter().map(|s| s.to_string()).collect(),
    };
    let counter = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) if t == "+0/+1" || t == "+1/+0" => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if game.obj(target).zone == Zone::Battlefield {
        add_counters_by(game, target, &counter, 1, Some(you));
    }
    Some(())
}
