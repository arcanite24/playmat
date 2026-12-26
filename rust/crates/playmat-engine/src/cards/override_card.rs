//! Override: "Counter target spell unless its controller pays {1} for each artifact you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("OverrideCard.OverrideEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let count = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out && o.controller == you && game.has_type(id, CardType::Artifact)
        })
        .count() as i32;
    if count <= 0 {
        return Some(());
    }
    let eff = EffectDef::CounterUnlessPaysEffect {
        cost: Vec::new(),
        generic: Some(Amount::Fixed(count)),
        exile: false,
        if_they_do: Vec::new(),
    };
    apply_each_effect(game, d, cx.item, &[eff], cx.legal, cx.source);
    if d.stopped() {
        return None;
    }
    Some(())
}
