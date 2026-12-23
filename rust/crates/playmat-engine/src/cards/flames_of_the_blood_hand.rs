//! `FlamesOfTheBloodHand.FlamesOfTheBloodHandReplacementEffect`:
//! "If that player or that planeswalker's controller would gain life this turn, that player gains no life instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "FlamesOfTheBloodHand.FlamesOfTheBloodHandReplacementEffect",
    &[EventType::GainLife],
    applies,
    replace,
)
.on_start(capture_player)];

fn capture_player(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let target = cx.targets.first().map(|(t, _)| *t)?;
    let player = match target {
        Target::Player(p) => p,
        Target::Obj(o) => {
            let obj = game.obj(o);
            if obj.zone == Zone::Battlefield {
                obj.controller
            } else {
                return Some(Vec::new());
            }
        }
    };
    Some(vec![(Target::Player(player), 0)])
}

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::GainLife && cx.target_player(0) == Some(ev.player)
}

fn replace(_game: &mut Game, _cx: &StaticCx, _ev: &mut Event) -> bool {
    true
}
