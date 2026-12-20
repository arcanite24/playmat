//! Thran Turbine: "At the beginning of your upkeep, you may add {C}{C}. This mana can't be spent to cast spells."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ThranTurbine.ThranTurbineEffect", apply),
    Handler::spend("ThranTurbine.ThranTurbineManaBuilder", spend),
];

/// Adds {C}{C} that can't be spent to cast spells (only abilities).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.player(0).or(game.active)?;
    let ability: AbilityDef = serde_json::from_value(serde_json::json!({
        "class": "ConditionalManaAbility",
        "filter": [],
        "spend": "ThranTurbine.ThranTurbineManaBuilder",
    }))
    .ok()?;
    let k = game.effect_mana.len();
    Arc::make_mut(&mut game.effect_mana).push(ability);
    game.player_mut(you)
        .conditional_pool
        .push((Mana { colorless: 2, ..Mana::default() }, cx.source_id(), EFFECT_MANA + k));
    Some(())
}

fn spend(_: &Game, cx: &SpendCx) -> bool {
    cx.ability
}
