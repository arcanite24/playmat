//! Doom's Time Platform: "Whenever you attack, exile target nonland card from your graveyard with two time counters
//! on it. If it doesn't have suspend, it gains suspend."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DoomsTimePlatform.DoomsTimePlatformEffect", apply)];

fn suspend_upkeep_ability() -> AbilityDef {
    AbilityDef::TriggeredAbility {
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
    }
}

fn suspend_play_ability() -> AbilityDef {
    AbilityDef::TriggeredAbility {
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
        rule: "When the last time counter is removed from this card, if it's exiled, you may cast it without paying its \
               mana cost if able."
            .into(),
    }
}

/// Exiles the targeted nonland card from your graveyard with two time counters and grants suspend if it lacks it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    let obj = game.obj_mut(card);
    obj.add_counters("time", 2);
    obj.suspended = true;
    let has_suspend = obj.def.abilities.iter().any(|a| {
        matches!(
            a,
            AbilityDef::SuspendAbility { .. }
                | AbilityDef::TriggeredAbility { on: Trigger::SuspendLastCounter, .. }
        )
    });
    if !has_suspend {
        if obj.printed_def.is_none() {
            obj.printed_def = Some(obj.def.clone());
        }
        let def = Arc::make_mut(&mut obj.def);
        def.abilities.push(suspend_upkeep_ability());
        def.abilities.push(suspend_play_ability());
    }
    Some(())
}
