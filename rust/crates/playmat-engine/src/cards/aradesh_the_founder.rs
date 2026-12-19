//! Aradesh, the Founder: "Whenever a creature you control attacks, if it enlisted a creature this combat, the creature
//! that attacked gains double strike until end of turn. If that creature's power is 4 or greater, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AradeshTheFounder.AradeshTheFounderEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(attacker) = cx.obj(0) else { return Some(()) };
    if game.obj(attacker).zone != Zone::Battlefield {
        return Some(());
    }
    let gain = EffectDef::GainAbilityTargetEffect {
        ability: Box::new(AbilityDef::DoubleStrikeAbility),
        duration: Duration::EndOfTurn,
    };
    cx.run_on(game, d, &[gain], vec![Target::Obj(attacker)]);
    if game.power_toughness(attacker).0 >= 4 {
        draw(game, cx.controller(), 1);
    }
    Some(())
}
