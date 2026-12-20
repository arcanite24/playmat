//! Canker Abomination: "As this creature enters, choose an opponent. This creature enters with a -1/-1 counter on it
//! for each creature that player controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CankerAbomination.CankerAbominationEffect", apply)];

/// Chooses an opponent (not targeting) and adds entering -1/-1 counters equal to the number of creatures they control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let src = cx.source_id();
    game.choosing_player = true;
    let chosen = choose_target(game, d, controller, &TargetDef::TargetOpponent, Some(src), "", false);
    game.choosing_player = false;
    if d.stopped() {
        return None;
    }
    let Some(Target::Player(opponent)) = chosen.and_then(|ts| ts.first().copied()) else {
        return Some(());
    };
    if log::kept(game) {
        let name = game.obj(src).def.name.clone();
        log::inform(game, format!("{name}: {} has chosen {}", log::player(controller), log::player(opponent)));
    }
    let amount = game
        .battlefield
        .iter()
        .filter(|&&p| game.obj(p).controller == opponent && game.has_type(p, CardType::Creature))
        .count() as i32;
    if amount > 0 {
        add_entering_counters_by(game, src, "-1/-1", amount, Some(controller));
    }
    Some(())
}
