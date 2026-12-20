//! Skullscorch: "Target player discards two cards at random unless that player has Skullscorch deal
//! 4 damage to them."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Skullscorch.SkullscorchDiscardEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    let spell_name = log::object(game, cx.source_id());
    let msg = format!("Have {spell_name} deal 4 damage to you?");
    if choose_use(game, d, player, &msg)? {
        deal_damage(game, cx.source_id(), Target::Player(player), 4, false);
        if log::kept(game) {
            let line = format!("{} has {spell_name} deal 4 to them", log::player(player));
            log::inform(game, line);
        }
    } else {
        discard_at_random(game, player, 2);
    }
    Some(())
}
