//! Taigam, Master Opportunist: "Flurry -- Whenever you cast your second spell each turn, copy it, then exile the spell
//! you cast with four time counters on it. If it doesn't have suspend, it gains suspend."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TaigamMasterOpportunist.TaigamMasterOpportunistEffect", apply)];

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
        rule: "When the last time counter is removed from this card, if it's exiled, you may cast it without paying its mana cost if able.".into(),
    }
}

/// Copies the second spell cast without choosing new targets, then exiles it with four time counters and gives it
/// suspend if it doesn't already have it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(spell) = cx.item.cast_spell else { return Some(()) };
    let original = game
        .stack
        .iter()
        .rev()
        .find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none())
        .cloned();
    let Some(orig) = original else { return Some(()) };
    copy_spell_with(game, d, &orig, you, false, false)?;
    Arc::make_mut(&mut game.stack).retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
    game.move_to(spell, Zone::Exile);
    if game.obj(spell).zone != Zone::Exile {
        return Some(());
    }
    let obj = game.obj_mut(spell);
    obj.add_counters("time", 4);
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
