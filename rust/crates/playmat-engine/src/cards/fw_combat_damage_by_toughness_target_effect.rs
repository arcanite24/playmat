//! CombatDamageByToughnessTargetEffect: "Target creature assigns combat damage equal to its toughness rather than
//! its power this turn." Handles the 0-arg constructor (`Duration.EndOfTurn`, Plagon, Lord of the Beach) not matched
//! directly by `transpile.py`.

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("CombatDamageByToughnessTargetEffect", apply).args(&["one_of:Duration.EndOfTurn"]),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let ability = AbilityDef::SimpleStaticAbility {
        effects: vec![EffectDef::CombatDamageByToughnessSourceEffect { duration: Duration::WhileOnBattlefield }],
        graveyard: false,
        rule: String::new(),
    };
    let e = EffectDef::GainAbilityTargetEffect {
        ability: Box::new(ability),
        duration: Duration::EndOfTurn,
    };
    cx.run(game, d, &[e]);
    Some(())
}
