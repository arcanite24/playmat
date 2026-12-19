//! Moratorium Stone: "{2}{W}{B}, {T}, Sacrifice Moratorium Stone: Exile target nonland card from a graveyard, all
//! other cards from graveyards with the same name as that card, and all permanents with that name."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MoratoriumStone.MoratoriumStoneEffect", apply)];

/// Exiles every card in all graveyards and every permanent on the battlefield sharing the targeted card's name.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else { return Some(()) };
    let name = game.obj(card).name().to_string();
    let mut gy_cards: Vec<ObjId> = Vec::new();
    for seat in 0..game.seats() {
        for &c in &game.player(seat).graveyard {
            if game.obj(c).name() == name {
                gy_cards.push(c);
            }
        }
    }
    for c in gy_cards {
        game.move_to(c, Zone::Exile);
    }
    let perms: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| !game.obj(o).phased_out && game.obj(o).name() == name)
        .collect();
    for p in perms {
        game.move_to(p, Zone::Exile);
    }
    Some(())
}
