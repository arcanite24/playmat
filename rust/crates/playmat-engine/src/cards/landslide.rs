//! Landslide: "Sacrifice any number of Mountains. Landslide deals that much damage to target player or planeswalker."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Landslide.LandslideEffect", apply)];

/// Lets the controller choose and sacrifice any number of Mountains they control, then deals that much damage to the
/// targeted player (matching XMage's `game.getPlayer(source.getFirstTarget())`).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let pool: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            let o = game.obj(p);
            o.controller == you && !o.phased_out && game.has_subtype(p, "Mountain")
        })
        .collect();
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &pool, &pool, 0, usize::MAX, &rule)?;
    if chosen.is_empty() {
        return Some(());
    }
    let mut amount = 0;
    for id in chosen {
        if game.obj(id).zone == Zone::Battlefield {
            sacrifice(game, id);
            if game.obj(id).zone != Zone::Battlefield {
                amount += 1;
            }
        }
    }
    if let Some(player) = cx.player(0) {
        deal_damage(game, cx.source_id(), Target::Player(player), amount, false);
    }
    Some(())
}
