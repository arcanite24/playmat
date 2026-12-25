//! Gemini Engine: "Whenever Gemini Engine attacks, create a colorless Construct artifact creature token named Twin
//! that's attacking. Its power is equal to Gemini Engine's power and its toughness is equal to Gemini Engine's
//! toughness. Sacrifice the token at end of combat."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GeminiEngine.GeminiEngineCreateTokenEffect", apply)];

/// Creates an attacking Construct artifact creature token named Twin with Gemini Engine's current (or LKI) power
/// and toughness, sacrificed at end of combat.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let (power, toughness) = if cx.source_on_battlefield(game) {
        game.power_toughness(src)
    } else {
        let o = game.obj(src);
        (o.power_lki.unwrap_or(0), o.toughness_lki.unwrap_or(0))
    };
    let token = crate::card::TokenDef {
        name: "Twin".into(),
        class: "GeminiEngineTwinToken".into(),
        types: vec![CardType::Artifact, CardType::Creature],
        colors: Vec::new(),
        subtypes: vec!["Construct".into()],
        supertypes: Vec::new(),
        power,
        toughness,
        abilities: Vec::new(),
        all_creature_types: false,
        loyalty: None,
        images: Default::default(),
        back: None,
        cost: String::new(),
    };
    let effect = EffectDef::CreateTokenEffect {
        token,
        amount: crate::card::Amount::Fixed(1),
        tapped_and_attacking: false,
        tapped: false,
        attacking: true,
        sacrifice_at_end_of_combat: false,
        sacrifice_at_next_end_step: false,
        haste_until_end_of_turn: false,
        also: None,
        additional_tokens: Vec::new(),
        attach_source: None,
    };
    let before: Vec<ObjId> = game.battlefield.iter().copied().collect();
    cx.run(game, d, &[effect]);
    if d.stopped() {
        return None;
    }
    let created: Vec<(ObjId, u32)> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| !before.contains(id) && game.obj(*id).token && game.obj(*id).def.name == "Twin")
        .map(|id| (id, game.obj(id).zcc))
        .collect();
    if !created.is_empty() {
        let delayed = Delayed {
            rule: "At end of combat, sacrifice Twin.".into(),
            sacrifice: created,
            warp_exile: Vec::new(),
            effects: Vec::new(),
            source_zcc: 0,
            fixed: Vec::new(),
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_end_of_combat
            .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, cx.controller()) });
    }
    Some(())
}
