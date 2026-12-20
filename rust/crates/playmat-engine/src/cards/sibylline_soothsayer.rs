//! Sibylline Soothsayer: "Temporal Foresight -- When Sibylline Soothsayer enters, reveal cards from the top of your
//! library until you reveal a nonland card with mana value 3 or greater. Exile that card with three time counters on
//! it. If it doesn't have suspend, it gains suspend. Put the rest on the bottom of your library in a random order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SibyllineSoothsayer.SibyllineSoothsayerEffect", apply)];

/// Adds suspend's upkeep and cast triggers to `card` in exile if it does not already have suspend.
fn grant_suspend(game: &mut Game, card: ObjId) {
    let o = game.obj_mut(card);
    o.add_counters("time", 3);
    o.suspended = true;
    if o.def.abilities.iter().any(|a| matches!(a.trigger(), Some(Trigger::StepBegins { suspended: true, .. }))) {
        return;
    }
    let mut def = (*o.def).clone();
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
    o.def = Arc::new(def);
}

/// Reveals from the top of your library until a nonland card with mana value 3 or greater is found, exiles it with
/// three time counters and suspend, and puts the rest on the bottom in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let lib = game.player(you).library.clone();
    if lib.is_empty() {
        return Some(());
    }
    let mut revealed = Vec::new();
    let mut hit = None;
    for c in lib {
        revealed.push(c);
        if !game.has_type(c, CardType::Land) && game.obj(c).def.mana_value() >= 3 {
            hit = Some(c);
            break;
        }
    }
    if let Some(card) = hit {
        let shown = revealed.iter().map(|&c| (c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc: cx.source.1,
            paren: false,
            cards: shown,
        });
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile && !game.obj(card).token {
            grant_suspend(game, card);
        }
    }
    let rest: Vec<ObjId> = revealed.into_iter().filter(|&c| game.obj(c).zone == Zone::Library).collect();
    if !rest.is_empty() && !put_on_library(game, d, you, &rest, false, false) {
        return None;
    }
    Some(())
}
