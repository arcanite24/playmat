//! Kediss, Emberclaw Familiar: "Whenever a commander you control deals combat damage to an opponent, it deals that
//! much damage to each other opponent. Partner"

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("KedissEmberclawFamiliar.KedissEmberclawFamiliarEffect", apply)];

/// Finds the commander that dealt the triggering combat damage and has it deal that much noncombat damage to each
/// other opponent.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(hit_player) = cx.player(0) else {
        return Some(());
    };
    let amount = cx.item.x;
    if amount <= 0 {
        return Some(());
    }
    let Some(commander) = game
        .watch
        .damage
        .iter()
        .rev()
        .find(|s| {
            s.combat
                && s.amount == amount
                && s.to == Target::Player(hit_player)
                && s.source_controller == you
                && game.obj(s.source).is_commander
        })
        .map(|s| s.source)
    else {
        return Some(());
    };
    for i in 1..game.seats() {
        let opp = (you + i) % game.seats();
        if opp == hit_player || game.player(opp).lost {
            continue;
        }
        deal_damage(game, commander, Target::Player(opp), amount, false);
    }
    Some(())
}
