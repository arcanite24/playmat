//! Extract from Darkness: "Each player mills two cards. Then put a creature card from a graveyard onto the
//! battlefield under your control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ExtractFromDarkness.ExtractFromDarknessEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let mut pool = Vec::new();
    for seat in 0..game.seats() {
        if game.player(seat).lost {
            continue;
        }
        for &c in &game.player(seat).graveyard {
            if game.obj(c).def.is(CardType::Creature) {
                pool.push(c);
            }
        }
    }
    if pool.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, controller, &pool, &pool, 1, 1, "creature card")?;
    if let Some(&card) = chosen.first() {
        if game.obj(card).zone == Zone::Graveyard {
            enter_battlefield(game, d, card, controller, false);
        }
    }
    Some(())
}
