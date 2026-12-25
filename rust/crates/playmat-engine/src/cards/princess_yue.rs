//! Princess Yue: "When Princess Yue dies, if she was a nonland creature, return this card to the battlefield tapped
//! under your control. She's a land named Moon. She gains '{T}: Add {C}.'"

use super::*;
use crate::state::ResolvedStatic;

const MOON_HANDLER: &str = "PrincessYue.PrincessYueTypeEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "PrincessYue.PrincessYueTriggeredAbility",
        "new DiesSourceTriggeredAbility(new PrincessYueReturnEffect())",
        was_nonland_creature,
    ),
    Handler::effect("PrincessYue.PrincessYueReturnEffect", return_as_moon),
    Handler::continuous("PrincessYue.PrincessYueTypeEffect", moon_affects, Layer::SetName(moon_name))
        .lasting()
        .and_layers(&[Layer::SetCardTypes(moon_types), Layer::Ability(moon_mana)]),
];

/// Intervening-if: Princess Yue was a nonland creature when she died.
fn was_nonland_creature(game: &Game, item: &StackItem) -> bool {
    let o = game.obj(item.card);
    let def = o.lki_def.as_deref().unwrap_or(&o.def);
    def.types.contains(&CardType::Creature) && !def.types.contains(&CardType::Land)
}

/// Returns Princess Yue from the graveyard to the battlefield tapped under your control as a land named Moon with
/// "{T}: Add {C}."
fn return_as_moon(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let card = cx.source_id();
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": MOON_HANDLER})).ok()?;
    game.entering_tapped = true;
    enter_battlefield(game, d, card, cx.controller(), false);
    if game.obj(card).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(card).zcc;
    let timestamp = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: cx.source_id(),
        controller: cx.controller(),
        timestamp,
        targets: vec![(Target::Obj(card), zcc)],
        until_turn_of: None,
        lasting: true,
    });
    Some(())
}

/// Applies only to the returned Moon permanent while it remains on the battlefield.
fn moon_affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield && cx.target_obj(game, 0) == Some(id)
}

fn moon_name(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Option<String> {
    Some("Moon".to_string())
}

fn moon_types(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Option<Vec<CardType>> {
    Some(vec![CardType::Land])
}

fn moon_mana(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    vec![AbilityDef::ColorlessManaAbility {
        effects: Vec::new(),
        cost: Vec::new(),
        no_tap: false,
        amount: 1,
        two_if_exiled: false,
        any_color_with: None,
        rule: "{T}: Add {C}.".into(),
    }]
}
