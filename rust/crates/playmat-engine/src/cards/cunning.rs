//! Cunning: "When enchanted creature attacks or blocks, sacrifice Cunning at the beginning of the next cleanup step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Cunning.SacrificeSourceBeginningCleanupStepEffect", apply)];

/// Registers a delayed trigger at the beginning of the next cleanup step to sacrifice Cunning if it is still on the
/// battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let delayed_ability = AbilityDef::TriggeredAbility {
        on: Trigger::CleanupStepPre,
        effects: vec![EffectDef::SacrificeSourceControllerEffect],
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
        rule: "Sacrifice {this} at the beginning of the next cleanup step.".into(),
    };
    create_delayed_trigger(game, cx.item, &delayed_ability, &[], cx.source, false, false, true);
    Some(())
}
