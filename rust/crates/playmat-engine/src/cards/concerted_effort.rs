//! Concerted Effort: "At the beginning of each upkeep, creatures you control gain flying until end of turn if a
//! creature you control has flying. The same is true for fear, first strike, double strike, landwalk, protection,
//! trample, and vigilance."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ConcertedEffort.ConcertedEffortEffect", apply)];

/// Grants each listed keyword, landwalk, and protection ability present on any creature you control to all creatures
/// you control until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| !game.obj(o).phased_out && game.obj(o).controller == you && game.has_type(o, CardType::Creature))
        .collect();
    let filter = Filter(vec![Pred::Type { t: CardType::Creature }]);
    let mut effects = Vec::new();
    let push_grant = |out: &mut Vec<EffectDef>, ab: AbilityDef| {
        out.push(EffectDef::GainAbilityControlledEffect {
            ability: Box::new(ab),
            duration: Duration::EndOfTurn,
            filter: filter.clone(),
            exclude_source: false,
        });
    };

    for ab in [
        AbilityDef::FlyingAbility,
        AbilityDef::FearAbility,
        AbilityDef::FirstStrikeAbility,
        AbilityDef::DoubleStrikeAbility,
    ] {
        if creatures.iter().any(|&c| game.has_ability(c, &ab)) {
            push_grant(&mut effects, ab);
        }
    }

    for &c in &creatures {
        let granted = game.granted_abilities(c);
        for ab in game.obj(c).def.abilities.iter().chain(granted.iter()) {
            if matches!(ab, AbilityDef::LandwalkAbility { .. }) && game.has_ability(c, ab) {
                push_grant(&mut effects, ab.clone());
            }
        }
    }

    for &c in &creatures {
        let granted = game.granted_abilities(c);
        for ab in game.obj(c).def.abilities.iter().chain(granted.iter()) {
            if matches!(
                ab,
                AbilityDef::ProtectionAbility { .. } | AbilityDef::ProtectionFromColorAbility { .. }
            ) && game.has_ability(c, ab)
            {
                push_grant(&mut effects, ab.clone());
            }
        }
    }

    for ab in [AbilityDef::TrampleAbility, AbilityDef::VigilanceAbility] {
        if creatures.iter().any(|&c| game.has_ability(c, &ab)) {
            push_grant(&mut effects, ab);
        }
    }

    if !effects.is_empty() {
        cx.run(game, d, &effects);
    }
    Some(())
}
