//! Fickle Efreet: "Whenever Fickle Efreet attacks or blocks, flip a coin at end of combat. If you lose the flip, an
//! opponent gains control of Fickle Efreet."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FickleEfreet.FickleEfreetChangeControlEffect", apply)];

/// Flips a winnable coin for the controller. On a loss, has the controller choose an opponent who permanently gains
/// control of Fickle Efreet.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let chosen_face = choose_use(game, d, controller, "Heads or tails?")?;
    let mut result = game.rng.next_boolean();
    if cards::any_replacement(game, cards::EventType::FlipCoins) {
        let mut ev = cards::Event {
            amount: i32::from(result),
            combat: chosen_face,
            source: Some(src),
            ..cards::Event::new(cards::EventType::FlipCoins, controller)
        };
        if cards::replace_event(game, &mut ev, 0) {
            result = chosen_face;
        } else {
            result = ev.amount != 0;
        }
    }
    if log::kept(game) {
        let face_name = |b: bool| if b { "Heads" } else { "Tails" };
        let from = log::source(game).map(|s| format!(" (source: {})", log::object(game, s))).unwrap_or_default();
        let p = log::player(controller);
        log::inform(game, format!("{} chose {}", p, face_name(chosen_face)));
        log::inform(game, format!("{} flipped {}{}", p, face_name(result), from));
    }
    if result != chosen_face {
        let picked = choose_target(game, d, controller, &TargetDef::TargetOpponent, Some(src), "", false)?;
        if let Some(Target::Player(opp)) = picked.first().copied() {
            let before = game.obj(src).controller;
            game.control_changes.push(crate::state::ControlChange {
                target: src,
                zcc: cx.source.1,
                to: opp,
                before,
                until: crate::state::ControlUntil::Forever,
            });
            if before != opp {
                set_controller(game, src, opp);
            }
            refresh_control(game);
            if log::kept(game) {
                log::inform(game, format!("{} has gained control of {}", log::player(opp), log::object(game, src)));
            }
        }
    }
    Some(())
}
