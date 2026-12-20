//! Apple of Eden, Isu Relic: "{T}, Pay 4 life, Sacrifice Apple of Eden: Look at target opponent's hand and exile
//! those cards face down. You may play those cards this turn, and mana of any type can be spent to cast them. Until
//! end of turn, whenever you play a land or cast a spell this way, its owner draws a card. At the beginning of the
//! next end step, return the exiled cards to their owner's hand. Activate only as a sorcery."

use super::*;
use crate::card::Filter;

const DRAW_EFFECT: &str = "AppleOfEdenIsuRelic.AppleOfEdenDrawOwnerEffect";
const LAND_TRIGGER: &str = "AppleOfEdenIsuRelic.AppleOfEdenLandTriggeredAbility";
const SPELL_TRIGGER: &str = "AppleOfEdenIsuRelic.AppleOfEdenSpellTriggeredAbility";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("AppleOfEdenIsuRelic.AppleOfEdenIsuRelicEffect", apply),
    Handler::effect("AppleOfEdenIsuRelic.AppleOfEdenDrawOwnerEffect", draw_owner),
    Handler::trigger(
        "AppleOfEdenIsuRelic.AppleOfEdenLandTriggeredAbility",
        "new PlayLandOrCastSpellTriggeredAbility(new DrawCardTargetEffect(1), true, false)",
        land_played_this_way,
    ),
    Handler::trigger(
        "AppleOfEdenIsuRelic.AppleOfEdenSpellTriggeredAbility",
        "new SpellCastControllerTriggeredAbility(new DrawCardTargetEffect(1), false)",
        spell_cast_this_way,
    ),
];

/// Exiles target opponent's hand face down, allows you to play those cards this turn spending mana of any type,
/// installs end-of-turn delayed triggers so the owner draws when you play or cast one of them, and schedules a
/// delayed return-to-hand at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let hand = game.player(opp).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let mut exiled_targets = Vec::new();
    let mut exiled_fixed = Vec::new();
    for card in hand {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            let zcc = game.obj(card).zcc;
            let turn = game.turn;
            let o = game.obj_mut(card);
            o.exiled_face_down = true;
            o.may_play = Some((you, turn));
            o.may_play_end_step = false;
            o.may_play_while = None;
            o.any_mana = true;
            o.cast_only = false;
            exiled_targets.push(Target::Obj(card));
            exiled_fixed.push((card, zcc));
        }
    }
    if exiled_fixed.is_empty() {
        return Some(());
    }
    let draw_effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": DRAW_EFFECT})).ok()?;
    let land_check = serde_json::from_value(serde_json::json!(LAND_TRIGGER)).ok()?;
    let spell_check = serde_json::from_value(serde_json::json!(SPELL_TRIGGER)).ok()?;
    let land_ability = AbilityDef::TriggeredAbility {
        on: Trigger::LandPlayed { who: "you".into(), from_exile: true },
        effects: vec![draw_effect.clone()],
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
        check: Some(land_check),
        rule: "Until end of turn, whenever you play a land this way, its owner draws a card.".into(),
    };
    let spell_ability = AbilityDef::TriggeredAbility {
        on: Trigger::SpellCast { filter: Filter::default(), who: "you".into(), from_exile: true },
        effects: vec![draw_effect],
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
        check: Some(spell_check),
        rule: "Until end of turn, whenever you play a land or cast a spell this way, that player draws a card.".into(),
    };
    let land_delayed = EffectDef::CreateDelayedTriggerEffect {
        ability: Box::new(land_ability),
        end_of_turn: true,
        until_end_of_next_turn: false,
        until_your_next_turn: false,
        once: false,
        no_copy_targets: false,
    };
    let spell_delayed = EffectDef::CreateDelayedTriggerEffect {
        ability: Box::new(spell_ability),
        end_of_turn: true,
        until_end_of_next_turn: false,
        until_your_next_turn: false,
        once: false,
        no_copy_targets: false,
    };
    cx.run_on(game, d, &[land_delayed, spell_delayed], exiled_targets);
    if d.stopped() {
        return None;
    }
    let delayed = Delayed {
        rule: "At the beginning of the next end step, return that creature to its owner's hand.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::ReturnToHandTargetEffect],
        source_zcc: cx.source.1,
        fixed: exiled_fixed,
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}

fn matches_exiled(game: &Game, holder: ObjId, id: ObjId) -> bool {
    let Some(dt) = game.delayed_triggers.iter().find(|d| d.holder == holder) else {
        return false;
    };
    let Some(ts) = dt.targets.first() else { return false };
    let Some(zccs) = dt.target_zcc.first() else { return false };
    let cur_zcc = game.obj(id).zcc;
    ts.iter().zip(zccs.iter()).any(|(t, z)| *t == Target::Obj(id) && cur_zcc == *z + 1)
}

fn land_played_this_way(game: &Game, item: &StackItem) -> bool {
    let Some(h) = item.from_delayed else { return false };
    if game.resolving_item.as_ref().is_some_and(|r| r.from_delayed == Some(h)) {
        return true;
    }
    let Some(land) = item.entering else { return false };
    matches_exiled(game, h, land)
}

fn spell_cast_this_way(game: &Game, item: &StackItem) -> bool {
    let Some(h) = item.from_delayed else { return false };
    if game.resolving_item.as_ref().is_some_and(|r| r.from_delayed == Some(h)) {
        return true;
    }
    let Some(spell) = item.cast_spell else { return false };
    matches_exiled(game, h, spell)
}

fn draw_owner(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let card = cx.item.cast_spell.or(cx.item.entering);
    if let Some(id) = card {
        let owner = game.obj(id).owner;
        draw(game, owner, 1);
    }
    Some(())
}
