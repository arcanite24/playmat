//! Donatello, Mutant Mechanic: "{T}: Put three +1/+1 counters on target artifact you control. If it isn't a creature,
//! it becomes a 0/0 Robot creature in addition to its other types. Activate only as a sorcery."

use super::*;
use crate::card::{Duration, TokenDef};

pub const HANDLERS: &[Handler] = &[Handler::effect("DonatelloMutantMechanic.DonatelloMutantMechanicEffect", apply)];

/// If the target artifact isn't a creature now, it becomes a 0/0 Robot creature in addition to its other types for as
/// long as it remains on the battlefield (`Duration.Custom` with a `FixedTarget`).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(o) = cx.obj(0) else { return Some(()) };
    if game.obj(o).zone != Zone::Battlefield || game.has_type(o, CardType::Creature) {
        return Some(());
    }
    let token = TokenDef {
        types: vec![CardType::Creature],
        subtypes: vec!["Robot".into()],
        power: 0,
        toughness: 0,
        ..Default::default()
    };
    let e = EffectDef::BecomesCreatureTargetEffect {
        token,
        duration: Duration::WhileOnBattlefield,
        lose_abilities: false,
        still_land: true,
        named: None,
    };
    cx.run_on(game, d, &[e], vec![Target::Obj(o)]);
    Some(())
}
