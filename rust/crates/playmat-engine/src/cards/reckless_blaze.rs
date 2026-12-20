//! Reckless Blaze: "Reckless Blaze deals 5 damage to each creature. Whenever a creature you control dealt damage this
//! way dies this turn, add {R}."

use super::*;
use crate::card::{AbilityDef, Trigger};
use crate::state::DelayedTrigger;

const DELAYED: &str = "RecklessBlaze.RecklessBlazeTriggeredAbility";
const ADD_RED: &str = "RecklessBlaze.RecklessBlazeEffect_AddRed";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("RecklessBlaze.RecklessBlazeEffect", apply),
    Handler::effect(ADD_RED, add_red),
    Handler::trigger(
        DELAYED,
        "new DiesCreatureTriggeredAbility(new BasicManaEffect(Mana.RedMana(1)), false)",
        delayed_check,
    ),
];

/// Deals 5 damage to each creature and installs a delayed trigger until end of turn adding {R} whenever a creature
/// you control dealt damage this way dies this turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let creatures: Vec<ObjId> =
        game.battlefield.iter().copied().filter(|&p| game.has_type(p, CardType::Creature)).collect();
    let mut damaged_objs = Vec::new();
    let mut damaged_zccs = Vec::new();
    for perm in creatures {
        let perm_zcc = game.obj(perm).zcc;
        if deal_damage(game, src, Target::Obj(perm), 5, false) > 0 {
            damaged_objs.push(Target::Obj(perm));
            damaged_zccs.push(perm_zcc);
        }
    }
    if damaged_objs.is_empty() {
        return Some(());
    }
    let check: TriggerHandler = serde_json::from_value(serde_json::json!(DELAYED)).ok()?;
    let mana_effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": ADD_RED})).ok()?;
    let ability = AbilityDef::TriggeredAbility {
        on: Trigger::DiesAll {
            filter: Filter(vec![Pred::Type { t: CardType::Creature }]),
            include_self: true,
            this_unfiltered: false,
            graveyard: false,
            batch: false,
            only_to_controller_graveyard: false,
        },
        effects: vec![mana_effect],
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
        check: Some(check),
        rule: "Whenever a creature you control dealt damage this way dies this turn, add {R}.".into(),
    };
    let mut def = (*game.obj(src).def).clone();
    def.abilities = vec![ability];
    let holder = game.create_obj(Arc::new(def), you, Zone::Command);
    game.obj_mut(holder).trigger_order = (1 << 32) + holder.0 as u64;
    game.delayed_triggers.push(DelayedTrigger {
        holder,
        source: (src, zcc),
        targets: vec![damaged_objs],
        target_zcc: vec![damaged_zccs],
        end_of_turn: true,
        until_end_of_next_turn: None,
        until_your_next_turn: None,
        once: false,
    });
    Some(())
}

/// Checks that the dying creature is one of the tracked damaged creatures controlled by the delayed trigger's
/// controller.
fn delayed_check(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.from_delayed == item.from_delayed && r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    let Some(holder) = item.from_delayed else { return false };
    let Some(dt) = game.delayed_triggers.iter().find(|d| d.holder == holder) else { return false };
    let Some((died, died_ctrl)) = item.died else { return false };
    if died_ctrl != item.controller {
        return false;
    }
    let (Some(objs), Some(zccs)) = (dt.targets.first(), dt.target_zcc.first()) else { return false };
    let died_zcc = game.obj(died).zcc;
    objs.iter()
        .zip(zccs.iter())
        .any(|(t, &z)| *t == Target::Obj(died) && (died_zcc == z || died_zcc == z + 1))
}

/// Adds {R} to the trigger controller's mana pool.
fn add_red(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    game.player_mut(cx.controller()).mana_pool.colored[Color::R.index()] += 1;
    Some(())
}
