//! Mathas, Fiend Seeker: "Menace. At the beginning of your end step, put a bounty counter on target creature an
//! opponent controls. For as long as that creature has a bounty counter on it, it has 'When this creature dies, each
//! opponent draws a card and gains 2 life.'"

use super::*;
use crate::state::DelayedTrigger;

const BOUNTY_TRIGGER: &str = "MathasFiendSeeker.BountyDiesTrigger";
const BOUNTY_DIES: &str = "MathasFiendSeeker.BountyDiesEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::continuous("MathasFiendSeeker.MathasFiendSeekerEffect", never, Layer::Ability(no_abilities))
        .on_start(register_bounty),
    Handler::trigger(
        BOUNTY_TRIGGER,
        "new DiesCreatureTriggeredAbility(new DrawCardAllEffect(1, TargetController.OPPONENT), false)",
        bounty_check,
    ),
    Handler::effect(BOUNTY_DIES, bounty_dies),
];

/// Registers a persistent delayed death trigger for the targeted creature because `Layer::Ability` handlers are
/// not queried after a permanent leaves the battlefield into the graveyard.
fn register_bounty(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let Some(target) = cx.target_obj(game, 0) else { return Some(Vec::new()) };
    if game.obj(target).zone != Zone::Battlefield || game.obj(target).counter("bounty") <= 0 {
        return Some(Vec::new());
    }
    let Some(check) = serde_json::from_value::<TriggerHandler>(serde_json::json!(BOUNTY_TRIGGER)).ok() else {
        return Some(Vec::new());
    };
    let Some(effect) =
        serde_json::from_value::<EffectDef>(serde_json::json!({"class": "CardEffect", "handler": BOUNTY_DIES})).ok()
    else {
        return Some(Vec::new());
    };
    let target_ctrl = game.obj(target).controller;
    let target_zcc = game.obj(target).zcc;
    let src = cx.source;
    let src_zcc = game.obj(src).zcc;
    let ability = AbilityDef::TriggeredAbility {
        on: Trigger::DiesAll {
            filter: Filter(vec![Pred::Type { t: CardType::Creature }]),
            include_self: true,
            this_unfiltered: false,
            graveyard: false,
            batch: false,
            only_to_controller_graveyard: false,
        },
        effects: vec![effect],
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
        rule: "When {this} dies, each opponent draws a card and gains 2 life.".into(),
    };
    let mut def = (*game.obj(src).def).clone();
    def.abilities = vec![ability];
    let holder = game.create_obj(Arc::new(def), target_ctrl, Zone::Command);
    game.obj_mut(holder).trigger_order = (1 << 32) + holder.0 as u64;
    game.delayed_triggers.push(DelayedTrigger {
        holder,
        source: (src, src_zcc),
        targets: vec![vec![Target::Obj(target)]],
        target_zcc: vec![vec![target_zcc]],
        end_of_turn: false,
        until_end_of_next_turn: None,
        until_your_next_turn: None,
        once: true,
    });
    Some(Vec::new())
}

/// Checks that the dying creature is the tracked permanent and still had a bounty counter on it when it died.
fn bounty_check(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.from_delayed == item.from_delayed && r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    let Some(holder) = item.from_delayed else { return false };
    let Some(dt) = game.delayed_triggers.iter().find(|d| d.holder == holder) else { return false };
    let Some((died, _died_ctrl)) = item.died else { return false };
    let (Some(objs), Some(zccs)) = (dt.targets.first(), dt.target_zcc.first()) else { return false };
    let died_zcc = game.obj(died).zcc;
    let matches_target = objs
        .iter()
        .zip(zccs.iter())
        .any(|(t, &z)| *t == Target::Obj(died) && (died_zcc == z || died_zcc == z + 1));
    if !matches_target {
        return false;
    }
    let bounty: i32 = game.obj(died).lki_counters.iter().filter(|(k, _)| k == "bounty").map(|(_, n)| *n).sum();
    bounty > 0
}

/// Each opponent of the dying creature's controller draws a card and gains 2 life.
fn bounty_dies(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some((_died, died_ctrl)) = cx.item.died else { return Some(()) };
    for i in 0..game.seats() {
        let p = (died_ctrl + i) % game.seats();
        if p != died_ctrl && !game.player(p).lost {
            draw(game, p, 1);
            gain_life(game, p, 2);
        }
    }
    Some(())
}

fn never(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    false
}

fn no_abilities(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    Vec::new()
}
