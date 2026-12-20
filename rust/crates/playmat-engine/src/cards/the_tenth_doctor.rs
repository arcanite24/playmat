//! The Tenth Doctor: "Allons-y! - Whenever you attack, exile cards from the top of your library until you exile a
//! nonland card. Put three time counters on it. If it doesn't have suspend, it gains suspend."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TheTenthDoctor.TheTenthDoctorEffect", apply)];

/// Exiles cards from the top of the controller's library until a nonland card is exiled, then puts three time
/// counters on that card and grants it suspend if it does not already have it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let library = game.player(you).library.clone();
    for card in library {
        game.move_to(card, Zone::Exile);
        if !game.has_type(card, CardType::Land) {
            if game.obj(card).zone == Zone::Exile && !game.obj(card).token {
                let o = game.obj_mut(card);
                o.add_counters("time", 3);
                o.suspended = true;
                let has_suspend = o
                    .def
                    .abilities
                    .iter()
                    .any(|a| matches!(a.trigger(), Some(Trigger::StepBegins { suspended: true, .. })));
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
                        rule: "At the beginning of your upkeep, if this card is suspended, remove a time counter from it."
                            .into(),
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
            return Some(());
        }
    }
    Some(())
}
