//! Hungry Hungry Heifer: "At the beginning of your upkeep, you may remove a counter from a permanent you control. If
//! you don't, sacrifice Hungry Hungry Heifer."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HungryHungryHeifer.HungryHungryHeiferEffect", apply)];

/// Lets the controller remove a counter from a permanent they control; if they don't, sacrifices Hungry Hungry Heifer.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let controller = cx.controller();
    let mut removed = false;
    if choose_use(game, d, controller, "Remove a counter from a permanent you control?")? {
        let possible: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| {
                game.obj(o).controller == controller
                    && !game.obj(o).phased_out
                    && game.obj(o).counters.iter().any(|(_, v)| *v > 0)
            })
            .collect();
        if !possible.is_empty() {
            let rule = item_rule(game, cx.item);
            let chosen = choose_cards(game, d, controller, &possible, &possible, 1, 1, &rule)?;
            if let Some(&perm) = chosen.first() {
                let kinds: Vec<String> =
                    game.obj(perm).counters.iter().filter(|(_, v)| *v > 0).map(|(k, _)| k.clone()).collect();
                let kind = match kinds.len() {
                    0 => None,
                    1 => Some(kinds[0].clone()),
                    _ => {
                        let q = Query::Choice {
                            message: format!("Choose a counter to remove from {}", game.obj(perm).name()),
                            choices: kinds.clone(),
                        };
                        loop {
                            match ask(game, d, controller, &q) {
                                Answer::Text(t) if kinds.contains(&t) => break Some(t),
                                Answer::Bool(false) => break None,
                                Answer::Stop => return None,
                                _ => {}
                            }
                            if d.stopped() {
                                return None;
                            }
                        }
                    }
                };
                if let Some(k) = kind {
                    game.obj_mut(perm).add_counters(&k, -1);
                    removed = true;
                }
            }
        }
    }
    if !removed && cx.source_on_battlefield(game) {
        sacrifice(game, cx.source_id());
    }
    Some(())
}
