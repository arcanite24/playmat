//! Feed the Pack: "At the beginning of your end step, you may sacrifice a nontoken creature. If you do, create X 2/2
//! green Wolf creature tokens, where X is the sacrificed creature's toughness."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("FeedThePack.FeedThePackEffect", apply).tokens(&["WolfToken"])];

/// Chooses a nontoken creature you control, sacrifices it, and creates X 2/2 green Wolf tokens where X is its toughness.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let candidates: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            let o = game.obj(p);
            o.controller == controller && !o.token && game.has_type(p, CardType::Creature)
        })
        .collect();
    if candidates.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, controller, &candidates, &candidates, 1, 1, &rule)?;
    let Some(&perm) = chosen.first() else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let toughness = game.power_toughness(perm).1;
    sacrifice(game, perm);
    if game.obj(perm).zone != Zone::Battlefield && toughness > 0 {
        if let Some(tok) = cx.tokens.first() {
            cx.create_tokens(game, d, tok, toughness);
        }
    }
    Some(())
}
