//! Discerning Taste: "Look at the top four cards of your library. Put one of them into your hand and the rest into
//! your graveyard. You gain life equal to the greatest power among creature cards put into your graveyard this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DiscerningTaste.DiscerningTasteEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let lib_len = game.player(you).library.len();
    if lib_len == 0 {
        return Some(());
    }
    let take_n = lib_len.min(4);
    let top: Vec<ObjId> = game.player(you).library[lib_len - take_n..].iter().rev().copied().collect();
    let picked = choose_cards(game, d, you, &top, &top, 1, 1, "card to put into your hand")?;
    let mut max_power = 0;
    for c in top {
        if picked.contains(&c) {
            game.move_to(c, Zone::Hand);
        } else {
            game.move_to(c, Zone::Graveyard);
            if game.obj(c).zone == Zone::Graveyard && game.has_type(c, CardType::Creature) {
                let p = game.power_toughness(c).0;
                if p > max_power {
                    max_power = p;
                }
            }
        }
    }
    if max_power > 0 {
        gain_life(game, you, max_power);
    }
    Some(())
}
