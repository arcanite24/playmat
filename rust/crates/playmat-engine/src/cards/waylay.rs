//! Waylay: "Create three 2/2 white Knight creature tokens. Exile them at the beginning of the next cleanup step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Waylay.WaylayEffect", apply).tokens(&["WaylayToken"])];

/// Creates three 2/2 white Knight creature tokens and schedules a delayed trigger to exile them at the beginning of
/// the next cleanup step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token) = cx.tokens.first() else { return Some(()) };
    let before = game.objs.len();
    cx.create_tokens(game, d, token, 3);
    if d.stopped() {
        return None;
    }
    let made: Vec<Target> = (before..game.objs.len())
        .map(|i| ObjId(i as u32))
        .filter(|&o| game.obj(o).token && game.obj(o).zone == Zone::Battlefield)
        .map(Target::Obj)
        .collect();
    if !made.is_empty() {
        let delayed_ability = AbilityDef::TriggeredAbility {
            on: Trigger::CleanupStepPre,
            effects: vec![EffectDef::ExileTargetEffect],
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
            rule: "Exile that permanent at the beginning of the next cleanup step.".into(),
        };
        create_delayed_trigger(game, cx.item, &delayed_ability, &[made], cx.source, false, false, true);
    }
    Some(())
}
