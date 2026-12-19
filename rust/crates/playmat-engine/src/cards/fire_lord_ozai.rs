//! Fire Lord Ozai: "Whenever Fire Lord Ozai attacks, you may sacrifice another creature. If you do, add an amount of
//! {R} equal to the sacrificed creature's power. Until end of combat, you don't lose this mana as steps end."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FireLordOzai.FireLordOzaiSacrificeEffect", apply)];

/// Optionally sacrifices another creature you control and adds that much red mana that persists until end of combat.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let src = cx.source_id();
    let cands: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| p != src && game.obj(p).controller == controller && game.has_type(p, CardType::Creature))
        .collect();
    let chosen = choose_cards(game, d, controller, &cands, &cands, 0, 1, &item_rule(game, cx.item))?;
    let Some(p) = chosen.first().copied() else {
        return Some(());
    };
    if game.obj(p).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(p).zcc;
    let power = game.power_toughness(p).0;
    sacrifice(game, p);
    if game.obj(p).zone == Zone::Battlefield && game.obj(p).zcc == zcc {
        return Some(());
    }
    if power > 0 {
        let amount = power as u32;
        let player = game.player_mut(controller);
        player.mana_pool.colored[Color::R.index()] += amount;
        player.combat_red += amount;
    }
    Some(())
}
