//! Gisa's Favorite Shovel: "Whenever equipped creature attacks, defending player sacrifices a creature. If they do,
//! you create a Walker token."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GisasFavoriteShovel.LucilleEffect", apply).tokens(&["WalkerToken"])];

/// Has the defending player sacrifice a creature; if they do, you create a Walker token.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let equip = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some((attached, _)) = game.obj(equip).attached_to else {
        return Some(());
    };
    let Some(defending) = game.obj(attached).attacking.or_else(|| cx.player(0)) else {
        return Some(());
    };
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.obj(o).controller == defending && game.has_type(o, CardType::Creature))
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, defending, &creatures, &creatures, 1, 1, &rule)?;
    if let Some(&perm) = chosen.first() {
        let old_zcc = game.obj(perm).zcc;
        sacrifice(game, perm);
        if game.obj(perm).zone != Zone::Battlefield || game.obj(perm).zcc != old_zcc {
            cx.create_tokens(game, d, &cx.tokens[0], 1);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
