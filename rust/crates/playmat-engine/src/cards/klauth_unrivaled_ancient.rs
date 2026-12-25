//! Klauth, Unrivaled Ancient: "Whenever Klauth, Unrivaled Ancient attacks, add X mana in any combination of colors,
//! where X is the total power of attacking creatures. Spend this mana only to cast spells. Until end of turn, you
//! don't lose this mana as steps and phases end."

use super::*;
use crate::card::Mana;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("KlauthUnrivaledAncient.KlauthUnrivaledAncientEffect", apply),
    Handler::spend("KlauthUnrivaledAncient.SpendOnlySpells", spend_only_spells),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let total_power: i32 = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out && o.attacking.is_some() && game.has_type(id, CardType::Creature)
        })
        .map(|id| game.power_toughness(id).0)
        .sum();
    if total_power <= 0 {
        return Some(());
    }
    let mut defaults = vec![0; 5];
    defaults[0] = total_power;
    let values = multi_amount(
        game,
        d,
        you,
        defaults,
        vec![(0, total_power); 5],
        (total_power, total_power),
        (None, Vec::new()),
    )?;
    let mut colored = [0u32; 5];
    for (k, v) in values.into_iter().enumerate().take(5) {
        colored[k] = v.max(0) as u32;
    }
    let mana = Mana { colored, colorless: 0 };
    if mana.total() == 0 {
        return Some(());
    }
    let ability: AbilityDef = serde_json::from_value(serde_json::json!({
        "class": "ConditionalManaAbility",
        "filter": [],
        "spend": "KlauthUnrivaledAncient.SpendOnlySpells",
    }))
    .ok()?;
    let k = game.effect_mana.len();
    Arc::make_mut(&mut game.effect_mana).push(ability);
    let idx = EFFECT_MANA + k;
    game.eot_conditional_mana.push(idx);
    game.player_mut(you).conditional_pool.push((mana, cx.source_id(), idx));
    Some(())
}

fn spend_only_spells(_game: &Game, cx: &SpendCx) -> bool {
    cx.spell()
}
