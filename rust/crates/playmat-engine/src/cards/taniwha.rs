//! Taniwha: "At the beginning of your upkeep, all lands you control phase out."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Taniwha.TaniwhaEffect", apply)];

/// Phases out every land the controller controls on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let lands: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.obj(o).controller == you && game.has_type(o, CardType::Land))
        .collect();
    for land in lands {
        phase_out(game, land);
    }
    Some(())
}
