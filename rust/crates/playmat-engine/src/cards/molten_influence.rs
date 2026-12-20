//! Molten Influence: "Counter target instant or sorcery spell unless its controller has Molten Influence deal 4
//! damage to them."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MoltenInfluence.MoltenInfluenceEffect", apply)];

/// Asks the targeted spell's controller whether to take 4 damage from Molten Influence; if not, counters the spell.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    if game.obj(spell).zone != Zone::Stack {
        return Some(());
    }
    let Some(ctrl) = game
        .stack
        .iter()
        .rev()
        .find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none())
        .map(|i| i.controller)
    else {
        return Some(());
    };
    if choose_use(game, d, ctrl, "Have Molten Influence do 4 damage to you?")? {
        deal_damage(game, cx.source_id(), Target::Player(ctrl), 4, false);
    } else {
        cx.run(game, d, &[EffectDef::CounterTargetEffect]);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
