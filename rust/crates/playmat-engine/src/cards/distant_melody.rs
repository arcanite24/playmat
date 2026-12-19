//! Distant Melody: "Choose a creature type. Draw a card for each permanent you control of that type."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DistantMelody.DistantMelodyEffect", apply)];

/// Chooses a creature type and draws a card for each creature you control of that type (matching XMage Java's
/// `FilterControlledCreaturePermanent`).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let q = Query::Choice { message: "Choose a creature type".into(), choices: Vec::new() };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let count = game
        .battlefield
        .iter()
        .filter(|p| {
            game.obj(**p).controller == you
                && game.has_type(**p, CardType::Creature)
                && game.has_subtype(**p, &chosen)
        })
        .count();
    if count > 0 {
        dredge_or_draw(game, d, you, count);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
