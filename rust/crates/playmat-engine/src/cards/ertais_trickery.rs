//! Ertai's Trickery: "Counter target spell if it was kicked."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect(
    "ErtaisTrickery.ErtaisTrickeryEffect",
    apply,
)
.effects(&["new CounterTargetEffect()"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else {
        return Some(());
    };
    let kicked = game.stack.iter().any(|it| it.card == spell && it.ability.is_none() && it.kicked);
    if kicked {
        cx.run(game, d, cx.effects);
    }
    Some(())
}
