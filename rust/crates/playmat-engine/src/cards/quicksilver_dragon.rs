//! Quicksilver Dragon: "{U}: If target spell has only one target and that target is Quicksilver Dragon, change that
//! spell's target to another creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("QuicksilverDragon.QuicksilverDragonEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell_id) = cx.obj(0) else { return Some(()) };
    let Some(at) = game.stack.iter().rposition(|i| i.card == spell_id && i.ability.is_none() && i.delayed.is_none())
    else {
        return Some(());
    };
    let total: usize = game.stack[at].targets.iter().map(|g| g.len()).sum();
    let first = game.stack[at].targets.iter().flatten().next().copied();
    if total == 1 && first == Some(Target::Obj(cx.source_id())) && !choose_new_targets(game, d, at, cx.controller(), true)
    {
        return None;
    }
    Some(())
}
