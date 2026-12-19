//! The Caves of Androzani: "II, III - For each non-Saga permanent, choose a counter on it. You may put an additional
//! counter of that kind on that permanent."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TheCavesOfAndrozani.TheCavesOfAndrozaniEffect", apply)];

/// Lets the controller choose any number of non-Saga permanents with counters on them, then for each chosen
/// permanent chooses one kind of counter already on it and adds another counter of that kind.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let possible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| !game.has_subtype(id, "Saga") && game.obj(id).counters.iter().any(|(_, v)| *v > 0))
        .collect();
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &possible, &possible, 0, usize::MAX, &rule)?;
    for perm in chosen {
        if game.obj(perm).zone != Zone::Battlefield {
            continue;
        }
        let mut counter_types: Vec<String> = Vec::new();
        for (name, v) in &game.obj(perm).counters {
            if *v > 0 && !counter_types.contains(name) {
                counter_types.push(name.clone());
            }
        }
        let kind = match counter_types.len() {
            0 => continue,
            1 => counter_types.into_iter().next()?,
            _ => {
                let choices = java_hash_order(counter_types);
                let message = format!("Choose a type of counter to add to {}", log::object(game, perm));
                let q = Query::Choice { message, choices: choices.clone() };
                loop {
                    match ask(game, d, you, &q) {
                        Answer::Text(t) if choices.contains(&t) => break t,
                        Answer::Stop => return None,
                        _ => {}
                    }
                    if d.stopped() {
                        return None;
                    }
                }
            }
        };
        add_counters_by(game, perm, &kind, 1, Some(you));
    }
    Some(())
}
