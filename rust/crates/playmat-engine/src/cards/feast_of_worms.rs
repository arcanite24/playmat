//! Feast of Worms: "Destroy target land. If that land was legendary, its controller sacrifices another land."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FeastOfWorms.FeastOfWormsEffect", apply)];

/// Matches XMage's FeastOfWormsEffect, which inspects `source.getSourceId()` rather than `source.getFirstTarget()`.
/// Because Feast of Worms is a sorcery, the source is never a permanent on the battlefield, so this normally no-ops.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let o = game.obj(src);
    if o.zone != Zone::Battlefield || o.zcc != cx.source.1 || !game.has_supertype(src, "Legendary") {
        return Some(());
    }
    let target_player = o.controller;
    let lands: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.obj(p).controller == target_player && game.has_type(p, CardType::Land))
        .collect();
    if lands.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, target_player, &lands, &lands, 1, 1, &rule)?;
    if let Some(&land) = chosen.first() {
        sacrifice(game, land);
    }
    Some(())
}
