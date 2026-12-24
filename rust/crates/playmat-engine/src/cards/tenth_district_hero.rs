//! Tenth District Hero: "{1}{W}, Collect evidence 2: Tenth District Hero becomes a Human Detective with base power
//! and toughness 4/4 and gains vigilance. {2}{W}, Collect evidence 4: If Tenth District Hero is a Detective, it
//! becomes a legendary creature named Mileva, the Stalwart, it has base power and toughness 5/5, and it gains 'Other
//! creatures you control have indestructible.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TenthDistrictHero.TenthDistrictHeroEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    if !game.has_subtype(src, "Detective") {
        return Some(());
    }
    let indestruct: AbilityDef = serde_json::from_value(serde_json::json!({
        "class": "SimpleStaticAbility",
        "effects": [{
            "class": "GainAbilityControlledEffect",
            "ability": {"class": "IndestructibleAbility"},
            "duration": "WhileOnBattlefield",
            "filter": [{"p": "type", "t": "CREATURE"}],
            "exclude_source": true
        }],
        "rule": "Other creatures you control have indestructible."
    }))
    .ok()?;
    let ts = game.timestamp();
    let old = game.obj(src).def.clone();
    let mut def = (*old).clone();
    def.name = "Mileva, the Stalwart".into();
    if !def.supertypes.iter().any(|s| s == "LEGENDARY") {
        def.supertypes.push("LEGENDARY".into());
    }
    if !def.types.contains(&CardType::Creature) {
        def.types.push(CardType::Creature);
    }
    def.abilities.push(indestruct);
    let o = game.obj_mut(src);
    if o.printed_def.is_none() {
        o.printed_def = Some(old);
    }
    o.def = Arc::new(def);
    o.base_pt = Some((5, 5));
    o.base_pt_at = ts;
    Some(())
}
