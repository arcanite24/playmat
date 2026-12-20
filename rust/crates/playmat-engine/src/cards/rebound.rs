//! Rebound: "Change the target of target spell that targets only a player. The new target must be a player."

use super::*;
use crate::card::TargetDef;

pub const HANDLERS: &[Handler] = &[Handler::effect("Rebound.ReboundEffect", apply)];

/// Changes the target of the targeted spell on the stack to a chosen player.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else {
        return Some(());
    };
    if !game.stack.iter().any(|s| s.card == spell) {
        return Some(());
    }
    let you = cx.controller();
    let tdef = TargetDef::TargetPlayer { min: 1, max: 1 };
    let rule = item_rule(game, cx.item);
    let chosen = choose_target(game, d, you, &tdef, Some(cx.source_id()), &rule, false)?;
    let Some(Target::Player(new_player)) = chosen.first().copied() else {
        return Some(());
    };
    if let Some(s) = Arc::make_mut(&mut game.stack).iter_mut().find(|s| s.card == spell) {
        s.targets = vec![vec![Target::Player(new_player)]];
        s.target_zcc = vec![vec![0]];
    }
    if log::kept(game) {
        let msg = format!("The target of the spell was changed to {}", log::player(new_player));
        log::inform(game, msg);
    }
    Some(())
}
