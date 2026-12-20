//! Assaultron Dominator: "Whenever an artifact creature you control attacks, you may pay {E}. If you do, put your
//! choice of a +1/+1, first strike, or trample counter on that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AssaultronDominator.AssaultronDominatorEffect", apply)];

const CHOICES: [(&str, &str); 3] = [
    ("+1/+1", "+1/+1"),
    ("First strike", "first strike"),
    ("Trample", "trample"),
];

/// Lets the controller choose a +1/+1, first strike, or trample counter and puts one on the attacking creature.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0) else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let you = cx.controller();
    let choices: Vec<String> = CHOICES.iter().map(|(label, _)| (*label).to_string()).collect();
    let q = Query::Choice { message: "Choose +1/+1, first strike, or trample counter".into(), choices };
    let counter_name = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => {
                if let Some((_, name)) = CHOICES.iter().find(|(label, _)| *label == t) {
                    break *name;
                }
            }
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    put_counters(game, creature, counter_name, 1, you);
    Some(())
}
