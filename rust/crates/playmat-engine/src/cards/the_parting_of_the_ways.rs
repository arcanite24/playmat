//! The Parting of the Ways: "I: Exile the top five cards of your library. For each nonland card exiled this way,
//! put a number of time counters on that card equal to its mana value. If it doesn't have suspend, it gains suspend."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ThePartingOfTheWays.ThePartingOfTheWaysEffect", apply)];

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
        rule: "When the last time counter is removed from {this}, if it's exiled, ".into(),
    }
}

/// Exiles the top five cards of the controller's library; for each nonland card remaining in exile, adds time
/// counters equal to its mana value, marks it suspended, and grants suspend abilities if it lacks them.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let top: Vec<ObjId> = game.player(you).library.iter().take(5).copied().collect();
    for &c in &top {
        game.move_to(c, Zone::Exile);
    }
    for c in top {
        if game.obj(c).zone != Zone::Exile || game.obj(c).token || game.has_type(c, CardType::Land) {
            continue;
        }
        let mv = game.obj(c).def.mana_value() as i32;
        let obj = game.obj_mut(c);
        if mv > 0 {
            obj.add_counters("time", mv);
        }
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
    }
    Some(())
}
