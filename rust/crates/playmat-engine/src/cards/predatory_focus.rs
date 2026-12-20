//! Predatory Focus: "You may have creatures you control assign their combat damage this turn as though they weren't blocked."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::as_though(
    "PredatoryFocus.PredatoryFocusEffect",
    AsThough::DamageNotBlocked(applies),
)
.on_start(ask_use)];

/// Asks once as Predatory Focus resolves; stores a marker target when the controller opts in
fn ask_use(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let yes = choose_use(
        game,
        d,
        cx.controller,
        "Have creatures you control deal combat damage this turn as though they weren't blocked?",
    )?;
    Some(if yes { vec![(Target::Player(cx.controller), 0)] } else { Vec::new() })
}

/// Applies without asking again to attackers controlled by the player who opted in
fn applies(game: &Game, cx: &StaticCx, attacker: ObjId) -> Option<bool> {
    (!cx.targets.is_empty() && game.obj(attacker).controller == cx.controller).then_some(false)
}
