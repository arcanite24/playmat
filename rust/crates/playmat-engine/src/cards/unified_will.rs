//! Unified Will: "Counter target spell if you control more creatures than that spell's controller."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("UnifiedWill.UnifiedWillEffect", apply)];

/// Counts non-phased-out creatures controlled by `seat`.
fn count_creatures(game: &Game, seat: Seat) -> usize {
    game.battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out && o.controller == seat && game.has_type(id, CardType::Creature)
        })
        .count()
}

/// Counters the targeted spell if the controller controls more creatures than that spell's controller.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    let Some(stack_item) = game.stack.iter().find(|i| i.card == spell) else {
        return Some(());
    };
    let spell_controller = stack_item.controller;
    if count_creatures(game, cx.controller()) > count_creatures(game, spell_controller) {
        cx.run(game, d, &[EffectDef::CounterTargetEffect]);
    }
    (!d.stopped()).then_some(())
}
