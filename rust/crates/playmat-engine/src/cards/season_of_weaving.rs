//! Season of Weaving: "Choose up to five {P} worth of modes. You may choose the same mode more than once.
//! {P}: Draw a card.
//! {P}{P}: Choose an artifact or creature you control. Create a token that's a copy of it.
//! {P}{P}{P}: Return each nonland, nontoken permanent to its owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SeasonOfWeaving.SeasonOfWeavingEffect", apply)
    .effects(&["new CreateTokenCopyTargetEffect()"])];

/// Lets the controller choose an artifact or creature they control (not targeting) and creates a token copy of it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let can: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|o| {
            game.obj(*o).controller == you
                && (game.has_type(*o, CardType::Artifact) || game.has_type(*o, CardType::Creature))
        })
        .collect();
    if can.is_empty() {
        return Some(());
    }
    let chosen = loop {
        match ask(game, d, you, &Query::Cards { objs: can.clone(), required: true }) {
            Answer::Obj(o) if can.contains(&o) => break o,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    cx.run_on(game, d, cx.effects, vec![Target::Obj(chosen)]);
    (!d.stopped()).then_some(())
}
