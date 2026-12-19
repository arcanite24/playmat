//! Sinister Concierge: "When Sinister Concierge dies, you may exile it and put three time counters on it. If you do,
//! exile up to one target creature and put three time counters on it. Each card exiled this way that doesn't have
//! suspend gains suspend."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SinisterConcierge.SinisterConciergeEffect", apply)];

/// Marks an exiled card as suspended with three time counters and grants suspend's triggered abilities if it lacks
/// them.
fn add_time_counters_and_suspend(game: &mut Game, card: ObjId) {
    if game.obj(card).zone != Zone::Exile || game.obj(card).token {
        return;
    }
    let o = game.obj_mut(card);
    o.add_counters("time", 3);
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

/// Exiles Sinister Concierge from your graveyard with three time counters and suspend, then exiles up to one target
/// creature with three time counters and suspend.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if game.obj(src).zone != Zone::Graveyard || game.obj(src).zcc != cx.source.1 {
        return Some(());
    }
    game.move_to(src, Zone::Exile);
    add_time_counters_and_suspend(game, src);
    if let Some(target) = cx.obj(0) {
        if game.obj(target).zone == Zone::Battlefield {
            game.move_to(target, Zone::Exile);
            add_time_counters_and_suspend(game, target);
        }
    }
    Some(())
}
