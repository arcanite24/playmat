//! The Ruinous Powers: "At the beginning of your upkeep, choose an opponent at random. Exile the top card of that
//! player's library. Until end of turn, you may play that card and you may spend mana as though it were mana of any
//! color to cast it. When you cast a spell this way, its owner loses life equal to its mana value."

use super::*;
use crate::card::Filter;

const LOSE_LIFE_EFFECT: &str = "TheRuinousPowers.TheRuinousPowersOwnerLoseLifeEffect";
const SPELL_TRIGGER: &str = "TheRuinousPowers.TheRuinousPowersTriggeredAbility";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TheRuinousPowers.TheRuinousPowersEffect", apply),
    Handler::effect("TheRuinousPowers.TheRuinousPowersOwnerLoseLifeEffect", owner_lose_life),
    Handler::trigger(
        "TheRuinousPowers.TheRuinousPowersTriggeredAbility",
        "new SpellCastControllerTriggeredAbility(new LoseLifeTargetEffect(0), false)",
        spell_cast_this_way,
    ),
];

/// Chooses an opponent at random, exiles the top card of their library, lets the controller play it until end of turn
/// spending mana as though it were mana of any color, and sets up an end-of-turn delayed trigger that makes its owner
/// lose life equal to its mana value when cast this way.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let opps: Vec<Seat> = game.opponents_of(you).into_iter().filter(|&p| !game.player(p).lost).collect();
    if opps.is_empty() {
        return Some(());
    }
    let idx = game.rng.next_int_bound(opps.len() as i32) as usize;
    let opp = opps[idx];
    let Some(&card) = game.player(opp).library.first() else {
        return Some(());
    };
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    let turn = game.turn;
    let o = game.obj_mut(card);
    o.may_play = Some((you, turn));
    o.may_play_end_step = false;
    o.may_play_while = None;
    o.any_mana = true;
    o.cast_only = false;

    let lose_life_effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": LOSE_LIFE_EFFECT})).ok()?;
    let spell_check = serde_json::from_value(serde_json::json!(SPELL_TRIGGER)).ok()?;
    let spell_ability = AbilityDef::TriggeredAbility {
        on: Trigger::SpellCast { filter: Filter::default(), who: "you".into(), from_exile: true },
        effects: vec![lose_life_effect],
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
        rule: "When you cast a spell this way, its owner loses life equal to its mana value.".into(),
    };
    let spell_delayed = EffectDef::CreateDelayedTriggerEffect {
        ability: Box::new(spell_ability),
        end_of_turn: true,
        until_end_of_next_turn: false,
        until_your_next_turn: false,
        once: false,
        no_copy_targets: false,
    };
    cx.run_on(game, d, &[spell_delayed], vec![Target::Obj(card)]);
    if d.stopped() {
        return None;
    }
    Some(())
}

fn spell_cast_this_way(game: &Game, item: &StackItem) -> bool {
    let Some(h) = item.from_delayed else { return false };
    if game.resolving_item.as_ref().is_some_and(|r| r.from_delayed == Some(h)) {
        return true;
    }
    let Some(spell) = item.cast_spell else { return false };
    let Some(dt) = game.delayed_triggers.iter().find(|dt| dt.holder == h) else {
        return false;
    };
    let Some(ts) = dt.targets.first() else { return false };
    let Some(zccs) = dt.target_zcc.first() else { return false };
    let cur_zcc = game.obj(spell).zcc;
    ts.iter().zip(zccs.iter()).any(|(t, z)| *t == Target::Obj(spell) && cur_zcc == *z + 1)
}

fn owner_lose_life(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if let Some(spell) = cx.item.cast_spell {
        let o = game.obj(spell);
        let owner = o.owner;
        let mv = o.def.mana_value() as i32;
        if mv > 0 {
            lose_life(game, owner, mv);
        }
    }
    Some(())
}
