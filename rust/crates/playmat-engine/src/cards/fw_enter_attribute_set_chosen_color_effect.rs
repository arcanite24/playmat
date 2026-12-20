//! EnterAttributeSetChosenColorEffect: sets the entering permanent's color to the color recorded by ChooseColorEffect.

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("EnterAttributeSetChosenColorEffect", apply),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let id = cx.source_id();
    let Some(color) = super::hall_of_triumph::chosen_color(game, id) else {
        return Some(());
    };
    let o = game.obj_mut(id);
    if o.printed_def.is_none() {
        o.printed_def = Some(o.def.clone());
    }
    let mut def = (*o.def).clone();
    def.colors = vec![color];
    o.def = Arc::new(def);
    Some(())
}
