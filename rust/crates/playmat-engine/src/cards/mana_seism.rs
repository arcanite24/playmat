//! Mana Seism: "Sacrifice any number of lands. Add {C} for each land sacrificed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ManaSeism.ManaSeismEffect", apply)];

/// Lets you sacrifice any number of lands you control and adds that much {C}.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let lands: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| !game.obj(o).phased_out && game.obj(o).controller == you && game.has_type(o, CardType::Land))
        .collect();
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &lands, &lands, 0, usize::MAX, &rule)?;
    let mut amount: u32 = 0;
    for land in chosen {
        if game.obj(land).zone == Zone::Battlefield {
            sacrifice(game, land);
            amount += 1;
        }
    }
    if amount > 0 {
        game.player_mut(you).mana_pool.colorless += amount;
    }
    Some(())
}
