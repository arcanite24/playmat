//! Agent's Toolkit: "Whenever a creature you control enters, you may move a counter from Agent's Toolkit onto that
//! creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AgentsToolkit.AgentToolkitMoveCounterEffect", apply)];

/// Prompts to choose a counter type on Agent's Toolkit and moves one counter of that type onto the entering creature.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(entering) = cx.item.entering else { return Some(()) };
    if game.obj(entering).zone != Zone::Battlefield {
        return Some(());
    }
    let choices: Vec<String> =
        game.obj(src).counters.iter().filter(|(_, n)| *n > 0).map(|(k, _)| k.clone()).collect();
    if choices.is_empty() {
        return Some(());
    }
    let q = Query::Choice { message: "Choose counter to move".into(), choices: choices.clone() };
    let picked = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) if choices.contains(&t) => break Some(t),
            Answer::Bool(false) | Answer::Text(_) => break None,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if let Some(name) = picked {
        let o = game.obj_mut(src);
        o.add_counters(&name, -1);
        o.counters.retain(|(_, k)| *k > 0);
        add_counters_by(game, entering, &name, 1, Some(you));
    }
    Some(())
}
