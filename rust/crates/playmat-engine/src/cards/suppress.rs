//! Suppress: "Target player exiles all cards from their hand face down. At the beginning of the end step of that
//! player's next turn, that player returns those cards to their hand."

use super::*;
use crate::state::DelayedTrigger;

pub const HANDLERS: &[Handler] = &[Handler::effect("Suppress.SuppressEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(p) = cx.player(0) else { return Some(()) };
    let hand = game.player(p).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    for c in hand {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            game.obj_mut(c).face_down = true;
            game.obj_mut(c).exiled_with = Some(cx.source);
            game.exiled_for_source.push((cx.source.0, cx.source.1, c));
        }
    }
    let ability = AbilityDef::TriggeredAbility {
        on: Trigger::StepBegins {
            step: "end".into(),
            who: if p == you { "you" } else { "opponent" }.into(),
            graveyard: false,
            suspended: false,
            command: true,
        },
        effects: vec![EffectDef::ReturnFromExileForSourceEffect { zone: "hand".into() }],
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
        rule: "At the beginning of the end step of that player's next turn, that player returns those cards to their hand.".into(),
    };
    let mut def = (*game.obj(cx.source.0).def).clone();
    def.abilities = vec![ability];
    let holder = game.create_obj(Arc::new(def), you, Zone::Command);
    game.obj_mut(holder).trigger_order = (1 << 32) + holder.0 as u64;
    game.delayed_triggers.push(DelayedTrigger {
        holder,
        source: cx.source,
        targets: Vec::new(),
        target_zcc: Vec::new(),
        end_of_turn: false,
        until_end_of_next_turn: None,
        until_your_next_turn: None,
        once: true,
    });
    Some(())
}
