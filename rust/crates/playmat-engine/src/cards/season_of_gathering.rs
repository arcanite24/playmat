//! Season of Gathering: "Choose up to five {P} worth of modes. You may choose the same mode more than once.
//! {P}: Put a +1/+1 counter on a creature you control. It gains vigilance and trample until end of turn.
//! {P}{P}: Choose artifact or enchantment. Destroy all permanents of the chosen type.
//! {P}{P}{P}: Draw cards equal to the greatest power among creatures you control."

use super::*;
use crate::card::{Duration, Filter, Pred};

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SeasonOfGathering.SeasonOfGatheringCounterEffect", counter_effect),
    Handler::effect("SeasonOfGathering.SeasonOfGatheringRemovalEffect", removal_effect),
];

/// Chooses a creature you control (without targeting), puts a +1/+1 counter on it, and gives it vigilance and trample
/// until end of turn.
fn counter_effect(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| game.obj(*id).controller == you && game.has_type(*id, CardType::Creature))
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    let q = Query::Cards { objs: creatures.clone(), required: true };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Obj(o) if creatures.contains(&o) => break o,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    add_counters_by(game, chosen, "+1/+1", 1, Some(you));
    let effects = [
        EffectDef::GainAbilityTargetEffect {
            ability: Box::new(AbilityDef::VigilanceAbility),
            duration: Duration::EndOfTurn,
        },
        EffectDef::GainAbilityTargetEffect {
            ability: Box::new(AbilityDef::TrampleAbility),
            duration: Duration::EndOfTurn,
        },
    ];
    cx.run_on(game, d, &effects, vec![Target::Obj(chosen)]);
    (!d.stopped()).then_some(())
}

/// Chooses artifact or enchantment and destroys all permanents of the chosen type.
fn removal_effect(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let choices: Vec<String> = ["Artifact", "Enchantment"].iter().map(|s| s.to_string()).collect();
    let q = Query::Choice { message: "Choose card type to destroy".into(), choices: choices.clone() };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) if choices.contains(&t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let card_type = match chosen.as_str() {
        "Artifact" => CardType::Artifact,
        _ => CardType::Enchantment,
    };
    let destroy = EffectDef::DestroyAllEffect { filter: Filter::of(vec![Pred::Type { t: card_type }]) };
    cx.run_on(game, d, &[destroy], Vec::new());
    (!d.stopped()).then_some(())
}
