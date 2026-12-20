//! Suspend: "Exile target creature and put two time counters on it. If it doesn't have suspend, it gains suspend."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Suspend.SuspendEffect", apply)];

/// Exiles the target creature; if it is a card now in exile, puts three time counters on it (matching XMage's
/// `SuspendAbility.addTimeCountersAndSuspend(card, 3, source, game)`), marks it suspended, and grants suspend's
/// triggered abilities if it lacks them.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    game.move_to(target, Zone::Exile);
    if game.obj(target).zone != Zone::Exile || game.obj(target).token {
        return Some(());
    }
    let o = game.obj_mut(target);
    o.add_counters("time", 3);
    o.suspended = true;
    if !o.def.abilities.iter().any(|a| matches!(a.trigger(), Some(Trigger::StepBegins { suspended: true, .. }))) {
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
    Some(())
}
