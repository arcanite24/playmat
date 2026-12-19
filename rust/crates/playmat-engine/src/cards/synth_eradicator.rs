//! Synth Eradicator: "Whenever Synth Eradicator attacks, exile the top card of your library. You may get {E}{E}. If you
//! don't, you may play that card this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SynthEradicator.SynthEradicatorEffect", apply)];

/// Exiles the top card of your library, then lets you choose between getting two energy counters or playing the
/// exiled card until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let top = game.player(you).library.first().copied();
    let mut main_message = String::from("You may get {E}{E}");
    let mut message_to_play = String::from("do nothing");
    let mut exiled = None;
    if let Some(card) = top {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            main_message.push_str(&format!(
                ". If you don't, you may play {} until end of turn.",
                log::object(game, card)
            ));
            message_to_play = format!("you may play {} until end of turn", game.obj(card).name());
            exiled = Some(card);
        }
    }
    let choice = ask_choice_bool(game, d, you, main_message, "get two energy counters", message_to_play)?;
    if choice {
        add_energy(game, you, 2);
    } else if let Some(card) = exiled {
        let turn = game.turn;
        let o = game.obj_mut(card);
        o.may_play = Some((you, turn));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.may_play_if = None;
        o.cast_only = false;
    }
    Some(())
}
