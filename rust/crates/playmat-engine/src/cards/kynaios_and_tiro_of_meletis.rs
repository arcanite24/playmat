//! Kynaios and Tiro of Meletis: "At the beginning of your end step, draw a card. Each player may put a land card
//! from their hand onto the battlefield, then each opponent who didn't draws a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KynaiosAndTiroOfMeletis.KynaiosAndTirosEffect", apply)];

/// Controller draws a card, each living player in turn order may put a land card from their hand onto the battlefield,
/// and each opponent who did not draws a card.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    draw(game, controller, 1);
    let seats = game.seats();
    let mut no_land_opponents = Vec::new();
    for offset in 0..seats {
        let seat = (controller + offset) % seats;
        if game.player(seat).lost {
            continue;
        }
        let lands: Vec<ObjId> = game
            .player(seat)
            .hand
            .iter()
            .copied()
            .filter(|&c| game.obj(c).def.types.contains(&CardType::Land))
            .collect();
        let mut played_land = false;
        if !lands.is_empty() && choose_use(game, d, seat, "Put a land card from your hand onto the battlefield?")? {
            let chosen = choose_cards(game, d, seat, &lands, &lands, 1, 1, "a land card")?;
            if let Some(&card) = chosen.first() {
                if game.obj(card).zone == Zone::Hand {
                    put_onto_battlefield(game, d, card, seat);
                    if d.stopped() {
                        return None;
                    }
                    played_land = true;
                }
            }
        }
        if !played_land && seat != controller {
            no_land_opponents.push(seat);
        }
    }
    for opp in no_land_opponents {
        draw(game, opp, 1);
    }
    Some(())
}
