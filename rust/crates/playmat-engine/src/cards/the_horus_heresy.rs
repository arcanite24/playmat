//! The Horus Heresy: "I -- For each opponent, gain control of up to one target nonlegendary creature that player
//! controls for as long as The Horus Heresy remains on the battlefield. II -- Draw a card for each creature you
//! control but don't own. III -- Starting with you, each player chooses a creature. Destroy each creature chosen this
//! way."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TheHorusHeresy.TheHorusHeresyControlEffect", gain_control),
    Handler::effect("TheHorusHeresy.TheHorusHeresyDestroyEffect", destroy_chosen),
];

fn gain_control(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let targets: Vec<Target> = cx.legal.iter().flatten().copied().collect();
    if targets.is_empty() {
        return Some(());
    }
    let e = EffectDef::GainControlTargetEffect { duration: "UntilSourceLeaves".into() };
    cx.run_on(game, d, &[e], targets);
    (!d.stopped()).then_some(())
}

fn destroy_chosen(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| !game.obj(id).phased_out && game.has_type(id, CardType::Creature))
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    let mut chosen = Vec::new();
    for k in 0..game.seats() {
        let p = (you + k) % game.seats();
        if game.player(p).lost {
            continue;
        }
        let picked = choose_cards(game, d, p, &creatures, &creatures, 1, 1, "creature to destroy")?;
        if let Some(&c) = picked.first() {
            if !chosen.contains(&c) {
                chosen.push(c);
            }
        }
    }
    for c in chosen {
        if game.obj(c).zone == Zone::Battlefield {
            destroy(game, c);
        }
    }
    Some(())
}
