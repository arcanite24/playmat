//! Shattergang Brothers: "Each other player sacrifices a creature / artifact / enchantment."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("ShattergangBrothers.ShattergangBrothersEffect", apply).args(&["filter"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(filter) = cx.filters.first() else { return Some(()) };
    let you = cx.controller();
    let src = cx.source_id();
    let rule = item_rule(game, cx.item);
    let others: Vec<Seat> =
        (1..game.seats()).map(|k| (you + k) % game.seats()).filter(|&p| !game.player(p).lost).collect();
    for p in others {
        let candidates: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| game.obj(id).controller == p && game.filter_matches(filter, p, Some(src), id))
            .collect();
        if candidates.is_empty() {
            continue;
        }
        let chosen = choose_cards(game, d, p, &candidates, &candidates, 1, 1, &rule)?;
        if let Some(&perm) = chosen.first() {
            sacrifice(game, perm);
        }
    }
    Some(())
}
