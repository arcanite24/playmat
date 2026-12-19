//! Full Flowering: "Populate X times."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FullFlowering.FullFloweringEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let x = cx.item.x.max(0);
    if x == 0 {
        return Some(());
    }
    let you = cx.controller();
    let rule = item_rule(game, cx.item);
    for _ in 0..x {
        let tokens: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|o| {
                game.obj(*o).token && game.obj(*o).controller == you && game.has_type(*o, CardType::Creature)
            })
            .collect();
        if tokens.is_empty() {
            continue;
        }
        let chosen = choose_cards(game, d, you, &tokens, &tokens, 1, 1, &rule)?;
        if let Some(&o) = chosen.first() {
            if log::kept(game) {
                let line = format!("Token selected for populate: {}", log::object(game, o));
                log::inform(game, line);
            }
            token_copy(game, d, o, you, None);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
