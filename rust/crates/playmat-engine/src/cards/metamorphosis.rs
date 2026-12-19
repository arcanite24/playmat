//! Metamorphosis: "As an additional cost to cast this spell, sacrifice a creature. Add X mana of any one color, where X
//! is 1 plus the sacrificed creature's mana value. Spend this mana only to cast creature spells."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Metamorphosis.MetamorphosisEffect", apply)];

/// Adds X mana of any one color (where X is 1 plus the sacrificed creature's mana value) to the controller's
/// conditional mana pool, spendable only to cast creature spells.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if cx.item.sacrificed.is_empty() {
        return Some(());
    }
    let amount = (cx.item.sacrificed_stats[2] + 1).max(0) as u32;
    if amount == 0 {
        return Some(());
    }
    let you = cx.controller();
    let owed = ManaCost { colored: [1; 5], ..ManaCost::default() };
    let all = Color::ALL.to_vec();
    let color = pick_color(game, d, you, &owed, &all, "Choose a color")?;
    let m = Mana::of(color, amount);
    let spec = serde_json::json!({
        "class": "ConditionalManaAbility",
        "filter": [{"p": "type", "t": "CREATURE"}],
    });
    let Ok(mut ability) = serde_json::from_value::<AbilityDef>(spec) else { return Some(()) };
    if let AbilityDef::ConditionalManaAbility { mana, .. } = &mut ability {
        *mana = Some(m);
    }
    let k = game.effect_mana.len();
    Arc::make_mut(&mut game.effect_mana).push(ability);
    game.player_mut(you).conditional_pool.push((m, cx.source_id(), EFFECT_MANA + k));
    Some(())
}
