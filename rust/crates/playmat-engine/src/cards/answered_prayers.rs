//! Answered Prayers: "Whenever a creature you control enters, you gain 1 life. If Answered Prayers isn't a creature,
//! it becomes a 3/3 Angel creature with flying in addition to its other types until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AnsweredPrayers.AnsweredPrayersEffect", apply)];

/// You gain 1 life; if Answered Prayers is still on the battlefield and isn't already a creature, it becomes a 3/3
/// Angel creature with flying in addition to its other types until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    gain_life(game, you, 1);
    if !cx.source_on_battlefield(game) || game.has_type(src, CardType::Creature) {
        return Some(());
    }
    let token = crate::card::TokenDef {
        name: "Angel".into(),
        class: String::new(),
        types: vec![CardType::Creature],
        colors: Vec::new(),
        subtypes: vec!["Angel".into()],
        supertypes: Vec::new(),
        power: 3,
        toughness: 3,
        abilities: vec![AbilityDef::FlyingAbility],
        all_creature_types: false,
        loyalty: None,
        images: std::collections::BTreeMap::new(),
        back: None,
        cost: String::new(),
    };
    let effect = EffectDef::BecomesCreatureSourceEffect {
        token,
        retain: true,
        duration: Duration::EndOfTurn,
    };
    cx.run(game, d, &[effect]);
    if d.stopped() {
        return None;
    }
    Some(())
}
