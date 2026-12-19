//! Delay: "Counter target spell. If the spell is countered this way, exile it with three time counters on it instead
//! of putting it into its owner's graveyard. If it doesn't have suspend, it gains suspend."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Delay.DelayEffect", apply)];

/// Counters the target spell into exile; if it is a card exiled this way, puts three time counters on it, marks it
/// suspended, and grants suspend's triggered abilities if it lacks them.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    if game.obj(spell).zone != Zone::Stack || cant_be_countered(game, spell) {
        return Some(());
    }
    note_countered(game, spell, cx.item.card, cx.controller());
    Arc::make_mut(&mut game.stack).retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
    game.move_to(spell, Zone::Exile);
    if game.obj(spell).zone != Zone::Exile || game.obj(spell).token {
        return Some(());
    }
    let o = game.obj_mut(spell);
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
