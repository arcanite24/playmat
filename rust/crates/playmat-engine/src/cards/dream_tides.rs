//! Dream Tides: "Creatures don't untap during their controllers' untap steps. At the beginning of each player's upkeep,
//! that player may choose any number of tapped nongreen creatures they control and pay {2} for each creature chosen
//! this way. If the player does, untap those creatures."

use super::*;
use crate::card::{Color, ManaCost};

pub const HANDLERS: &[Handler] = &[Handler::effect("DreamTides.DreamTidesEffect", apply)];

/// Lets the upkeep player repeatedly choose a tapped nongreen creature they control, pay {2}, and untap it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0).or(game.active) else { return Some(()) };
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let cost = ManaCost::parse("{2}").ok()?;
    let candidates_for = |game: &Game| -> Vec<ObjId> {
        game.battlefield
            .iter()
            .copied()
            .filter(|&p| {
                game.obj(p).controller == player
                    && game.has_type(p, CardType::Creature)
                    && game.obj(p).tapped
                    && !game.colors(p).contains(&Color::G)
            })
            .collect()
    };
    while !game.player(player).lost {
        let candidates = candidates_for(game);
        if candidates.is_empty() {
            break;
        }
        if !choose_use(game, d, player, "Pay {2} and untap a tapped nongreen creature under your control?")? {
            break;
        }
            let chosen = choose_cards(game, d, player, &candidates, &candidates, 1, 1, "tapped nongreen creature")?;
            if let Some(creature) = chosen.first().copied() {
                if pay_mana(game, d, player, &cost) {
                    if game.obj(creature).zone == Zone::Battlefield {
                        untap_permanent(game, creature);
                    }
                } else if d.stopped() {
                    return None;
                }
            }
    }
    Some(())
}
