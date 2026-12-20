//! Olivia, Crimson Bride: "Flying, haste. Whenever Olivia, Crimson Bride attacks, return target creature card from
//! your graveyard to the battlefield tapped and attacking. It gains 'When you don't control a legendary Vampire, exile
//! this creature.'"

use super::*;
use crate::card::{Cmp, Filter, Pred};

const ABILITY_HANDLER: &str = "OliviaCrimsonBride.OliviaCrimsonBrideAbility";
const EXILE_HANDLER: &str = "OliviaCrimsonBride.OliviaCrimsonBrideExileEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("OliviaCrimsonBride.OliviaCrimsonBrideEffect", apply),
    Handler::effect("OliviaCrimsonBride.OliviaCrimsonBrideExileEffect", exile_source),
    Handler::continuous("OliviaCrimsonBride.OliviaCrimsonBrideAbility", affects, Layer::Ability(grant_ability))
        .lasting(),
];

/// Returns the targeted creature card from your graveyard to the battlefield tapped and attacking, and grants it the
/// lasting state-triggered ability that exiles it when its controller controls no legendary Vampire.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    if !put_cards(game, d, you, &[card], crate::card::PutCards::BattlefieldTapped) {
        return None;
    }
    if game.obj(card).zone != Zone::Battlefield {
        return Some(());
    }
    let defender = game.opponent(you);
    let pw = choose_defender(game, d, you, defender)?;
    let o = game.obj_mut(card);
    o.attacking = Some(defender);
    o.attacking_pw = pw;
    join_combat(game, card);

    let effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": ABILITY_HANDLER})).ok()?;
    resolve_static(game, d, &effect, cx.source_id(), you, &[vec![Target::Obj(card)]])
}

/// Applies only to the returned permanent while it remains the same battlefield object.
fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

/// Grants the state trigger "When you don't control a legendary Vampire, exile this creature."
fn grant_ability(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let Some(exile_effect) =
        serde_json::from_value::<EffectDef>(serde_json::json!({"class": "CardEffect", "handler": EXILE_HANDLER})).ok()
    else {
        return Vec::new();
    };
    let filter = Filter::of(vec![
        Pred::Supertype { s: "LEGENDARY".into() },
        Pred::Subtype { s: "Vampire".into() },
    ]);
    vec![AbilityDef::TriggeredAbility {
        on: Trigger::ControlsPermanents { filter, cmp: Cmp::FewerThan, n: 1 },
        effects: vec![exile_effect],
        targets: Vec::new(),
        optional: false,
        condition: None,
        trigger_condition: None,
        set_target_pointer: false,
        set_target_pointer_player: false,
        limit_per_turn: None,
        once_each_turn: false,
        modes: Vec::new(),
        mode_count: None,
        that_player_controls: false,
        that_player_name: None,
        that_player_owned: false,
        check: None,
        rule: "When you don't control a legendary Vampire, exile this creature.".into(),
    }]
}

/// Exiles the permanent if it is still the same object on the battlefield.
fn exile_source(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if cx.source_on_battlefield(game) {
        game.move_to(cx.source_id(), Zone::Exile);
    }
    Some(())
}
