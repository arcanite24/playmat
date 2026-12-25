//! Karn, Legacy Reforged: "At the beginning of your upkeep, add {C} for each artifact you control. This mana can't
//! be spent to cast nonartifact spells. Until end of turn, you don't lose this mana as steps and phases end."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KarnLegacyReforged.KarnLegacyReforgedEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let artifacts = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == you && game.has_type(id, CardType::Artifact))
        .count() as u32;
    if artifacts == 0 {
        return Some(());
    }
    let ability: AbilityDef = serde_json::from_value(serde_json::json!({
        "class": "ConditionalManaAbility",
        "colorless": true,
        "any_abilities": true,
        "filter": [{"p": "type", "t": "ARTIFACT"}],
    }))
    .ok()?;
    let k = game.effect_mana.len();
    Arc::make_mut(&mut game.effect_mana).push(ability);
    let idx = EFFECT_MANA + k;
    game.eot_conditional_mana.push(idx);
    game.player_mut(you).conditional_pool.push((Mana { colorless: artifacts, ..Mana::default() }, cx.source_id(), idx));
    Some(())
}
