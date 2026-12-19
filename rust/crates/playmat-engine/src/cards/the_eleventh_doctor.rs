//! The Eleventh Doctor: "I. AM. TALKING! - Whenever The Eleventh Doctor deals combat damage to a player, you may
//! exile a card from your hand with a number of time counters on it equal to its mana value. If it doesn't have
//! suspend, it gains suspend."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TheEleventhDoctor.TheEleventhDoctorEffect", apply)];

/// Marks an exiled card as suspended with `amount` time counters (if > 0) and grants suspend's triggered abilities
/// if it lacks them.
fn add_time_counters_and_suspend(game: &mut Game, card: ObjId, amount: i32) {
    if game.obj(card).zone != Zone::Exile || game.obj(card).token {
        return;
    }
    let o = game.obj_mut(card);
    if amount > 0 {
        o.add_counters("time", amount);
    }
    o.suspended = true;
    let has_suspend = o.def.abilities.iter().any(|a| {
        matches!(
            a,
            AbilityDef::SuspendAbility { .. }
                | AbilityDef::TriggeredAbility { on: Trigger::StepBegins { suspended: true, .. }, .. }
                | AbilityDef::TriggeredAbility { on: Trigger::SuspendLastCounter, .. }
        )
    });
    if !has_suspend {
        let old = o.def.clone();
        let mut def = (*old).clone();
        def.abilities.push(AbilityDef::TriggeredAbility {
            on: Trigger::StepBegins {
                step: "upkeep".into(),
                who: "you".into(),
                graveyard: false,
                suspended: true,
                command: false,
            },
            effects: vec![EffectDef::SuspendRemoveTimeCounterEffect],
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
            rule: "At the beginning of your upkeep, if this card is suspended, remove a time counter from it.".into(),
        });
        def.abilities.push(AbilityDef::TriggeredAbility {
            on: Trigger::SuspendLastCounter,
            effects: vec![EffectDef::SuspendPlayCardEffect],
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
            rule: "When the last time counter is removed from {this}, if it's exiled, ".into(),
        });
        if o.printed_def.is_none() {
            o.printed_def = Some(old);
        }
        o.def = Arc::new(def);
    }
}

/// Lets the controller exile a card from their hand with time counters equal to its mana value and grants it suspend
/// if it doesn't have suspend.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &hand, &hand, 0, 1, &rule)?;
    let Some(&card) = chosen.first() else { return Some(()) };
    if game.obj(card).zone != Zone::Hand {
        return Some(());
    }
    let mv = game.obj(card).def.mana_value() as i32;
    game.move_to(card, Zone::Exile);
    add_time_counters_and_suspend(game, card, mv);
    Some(())
}
