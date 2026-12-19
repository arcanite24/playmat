//! Plague Reaver: "At the beginning of your end step, sacrifice each other creature you control. Discard two cards,
//! Sacrifice Plague Reaver: Choose target opponent. Return Plague Reaver to the battlefield under that player's
//! control at the beginning of their next upkeep."

use super::*;
use crate::state::DelayedTrigger;

const DELAYED: &str = "PlagueReaver.PlagueReaverDelayedTriggeredAbility";
const RETURN: &str = "PlagueReaver.PlagueReaverReturnEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("PlagueReaver.PlagueReaverSacrificeEffect", sacrifice_others),
    Handler::effect("PlagueReaver.PlagueReaverTriggerEffect", schedule_return),
    Handler::effect(RETURN, return_reaver),
    Handler::trigger(
        DELAYED,
        "new BeginningOfUpkeepTriggeredAbility(TargetController.EACH_PLAYER, new PlagueReaverReturnEffect(), false)",
        is_target_players_upkeep,
    ),
];

/// Sacrifices each other creature controlled by the ability's controller.
fn sacrifice_others(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let others: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            p != src
                && !game.obj(p).phased_out
                && game.obj(p).controller == you
                && game.has_type(p, CardType::Creature)
        })
        .collect();
    for p in others {
        if game.obj(p).zone == Zone::Battlefield {
            sacrifice(game, p);
        }
    }
    Some(())
}

/// Schedules a one-shot delayed trigger for the target opponent's next upkeep to return Plague Reaver under their
/// control.
fn schedule_return(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let you = cx.controller();
    let src = cx.source_id();
    let expected_zcc = cx.source.1 + 1;

    let check: TriggerHandler = serde_json::from_value(serde_json::json!(DELAYED)).ok()?;
    let ret_effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": RETURN})).ok()?;
    let ability = AbilityDef::TriggeredAbility {
        on: Trigger::StepBegins {
            step: "upkeep".into(),
            who: "any".into(),
            graveyard: false,
            suspended: false,
            command: true,
        },
        effects: vec![ret_effect],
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
        rule: "Return {this} to the battlefield under that player's control at the beginning of their next upkeep."
            .into(),
    };
    let mut def = (*game.obj(src).def).clone();
    def.abilities = vec![ability];
    let holder = game.create_obj(Arc::new(def), you, Zone::Command);
    game.obj_mut(holder).trigger_order = (1 << 32) + holder.0 as u64;
    game.delayed_triggers.push(DelayedTrigger {
        holder,
        source: cx.source,
        targets: vec![vec![Target::Player(target_player)], vec![Target::Obj(src)]],
        target_zcc: vec![vec![0], vec![expected_zcc]],
        end_of_turn: false,
        until_end_of_next_turn: None,
        until_your_next_turn: None,
        once: true,
    });
    Some(())
}

/// Checks whether the current upkeep belongs to the chosen opponent.
fn is_target_players_upkeep(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.from_delayed == item.from_delayed && r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    let target_player = item
        .from_delayed
        .and_then(|h| game.delayed_triggers.iter().find(|dt| dt.holder == h))
        .and_then(|dt| dt.targets.first().and_then(|ts| ts.first()).copied())
        .or_else(|| item.targets.first().and_then(|ts| ts.first()).copied());
    let Some(Target::Player(target_player)) = target_player else {
        return false;
    };
    game.active == Some(target_player)
}

/// Returns Plague Reaver to the battlefield under the chosen opponent's control if it is still the tracked card.
fn return_reaver(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(Target::Player(target_player)) = cx.item.targets.first().and_then(|ts| ts.first()).copied() else {
        return Some(());
    };
    let Some(Target::Obj(card)) = cx.item.targets.get(1).and_then(|ts| ts.first()).copied() else {
        return Some(());
    };
    let Some(expected_zcc) = cx.item.target_zcc.get(1).and_then(|zs| zs.first()).copied() else {
        return Some(());
    };
    let o = game.obj(card);
    if !o.token && o.zcc == expected_zcc && o.zone != Zone::Battlefield {
        enter_battlefield(game, d, card, target_player, false);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
