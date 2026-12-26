//! Jetfire, Ingenious Scientist: "Flying.
//! Remove one or more +1/+1 counters from among artifacts you control: Target player adds that much {C}. This mana
//! can't be spent to cast nonartifact spells. Convert Jetfire."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("JetfireIngeniousScientist.JetfireIngeniousScientistEffect", apply)];

/// Adds {C} equal to the number of +1/+1 counters removed to the target player's conditional mana pool, spendable
/// on activated abilities or artifact spells (matching PowerstoneToken.makeBuilder).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else {
        return Some(());
    };
    let amount = cx.item.x;
    if amount < 1 {
        return Some(());
    }
    let m = Mana { colorless: amount as u32, ..Mana::default() };
    let spec = serde_json::json!({
        "class": "ConditionalManaAbility",
        "any_abilities": true,
        "colorless": true,
        "filter": [{"p": "type", "t": "ARTIFACT"}],
    });
    let Ok(mut ability) = serde_json::from_value::<AbilityDef>(spec) else {
        return Some(());
    };
    if let AbilityDef::ConditionalManaAbility { mana, .. } = &mut ability {
        *mana = Some(m);
    }
    let k = game.effect_mana.len();
    Arc::make_mut(&mut game.effect_mana).push(ability);
    game.player_mut(player).conditional_pool.push((m, cx.source_id(), EFFECT_MANA + k));
    Some(())
}
