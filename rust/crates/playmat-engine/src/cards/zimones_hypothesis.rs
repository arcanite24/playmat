//! Zimone's Hypothesis: "You may put a +1/+1 counter on a creature. Then choose odd or even. Return each creature
//! with power of the chosen quality to its owner's hand. (Zero is even.)"

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ZimonesHypothesis.ZimonesHypothesisCounterEffect", maybe_put_counter),
    Handler::effect("ZimonesHypothesis.ZimonesHypothesisBounceEffect", bounce_parity),
];

fn maybe_put_counter(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.has_type(id, CardType::Creature))
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &creatures, &creatures, 0, 1, "Choose a creature")?;
    if let Some(&target) = chosen.first() {
        if game.obj(target).zone == Zone::Battlefield {
            put_counters(game, target, "+1/+1", 1, you);
        }
    }
    Some(())
}

fn bounce_parity(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let q = Query::Choice { message: "Odd or even?".into(), choices: vec!["Odd".into(), "Even".into()] };
    let want_odd = loop {
        match ask(game, d, you, &q) {
            Answer::Index(0) => break true,
            Answer::Index(1) => break false,
            Answer::Stop => return None,
            _ => {}
        }
    };
    let rem = if want_odd { 1 } else { 0 };
    let to_bounce: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.has_type(id, CardType::Creature) && game.power_toughness(id).0.rem_euclid(2) == rem)
        .collect();
    for id in to_bounce {
        if game.obj(id).zone == Zone::Battlefield {
            game.move_to(id, Zone::Hand);
        }
    }
    Some(())
}
