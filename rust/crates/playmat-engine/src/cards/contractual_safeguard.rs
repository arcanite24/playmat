//! Contractual Safeguard: "Addendum: If you cast this spell during your main phase, put a shield counter on a
//! creature you control. Choose a kind of counter on a creature you control. Put a counter of that kind on each other
//! creature you control."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ContractualSafeguard.ContractualSafeguardFirstEffect", apply_first),
    Handler::effect("ContractualSafeguard.ContractualSafeguardSecondEffect", apply_second),
];

/// During your main phase, chooses a creature you control (untargeted) and puts a shield counter on it.
fn apply_first(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if !game.condition_holds(Some(&crate::card::Condition::MyMainPhase), you, cx.source_id()) {
        return Some(());
    }
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| !game.obj(o).phased_out && game.obj(o).controller == you && game.has_type(o, CardType::Creature))
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    let chosen = choose_cards_rounds(game, d, you, &creatures, 1, 1)?;
    if let Some(&target) = chosen.first() {
        if game.obj(target).zone == Zone::Battlefield {
            put_counters(game, target, "shield", 1, you);
        }
    }
    Some(())
}

/// Choose a kind of counter on a creature you control, then put one counter of that kind on each other creature you
/// control.
fn apply_second(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let candidates: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| {
            let obj = game.obj(o);
            !obj.phased_out
                && obj.controller == you
                && game.has_type(o, CardType::Creature)
                && obj.counters.iter().any(|(_, n)| *n > 0)
        })
        .collect();
    if candidates.is_empty() {
        return Some(());
    }
    let chosen_creatures = choose_cards_rounds(game, d, you, &candidates, 1, 1)?;
    let Some(&picked) = chosen_creatures.first() else {
        return Some(());
    };
    let mut types: Vec<String> = Vec::new();
    for (name, n) in &game.obj(picked).counters {
        if *n > 0 && !types.contains(name) {
            types.push(name.clone());
        }
    }
    if types.is_empty() {
        return Some(());
    }
    let chosen_type = if types.len() == 1 {
        types[0].clone()
    } else {
        let q = Query::Choice {
            message: "Choose a kind of counter to add to each other creature you control".into(),
            choices: types.clone(),
        };
        loop {
            match ask(game, d, you, &q) {
                Answer::Text(t) if types.contains(&t) => break t,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        }
    };
    let others: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| {
            o != picked
                && !game.obj(o).phased_out
                && game.obj(o).controller == you
                && game.has_type(o, CardType::Creature)
        })
        .collect();
    for o in others {
        add_counters_by(game, o, &chosen_type, 1, Some(you));
    }
    Some(())
}
