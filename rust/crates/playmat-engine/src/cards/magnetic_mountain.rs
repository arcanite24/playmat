//! Magnetic Mountain: "Blue creatures don't untap during their controllers' untap steps. At the beginning of each
//! player's upkeep, that player may choose any number of tapped blue creatures they control and pay {4} for each
//! creature chosen this way. If the player does, untap those creatures."

use super::*;
use crate::card::{Color, ManaCost};

pub const HANDLERS: &[Handler] = &[Handler::effect("MagneticMountain.MagneticMountainEffect", apply)];

/// Loops letting the active player choose a tapped blue creature they control and pay {4} to untap it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(active) = cx.player(0).or(game.active) else {
        return Some(());
    };
    let cost = ManaCost::parse("{4}").ok()?;
    loop {
        let pool: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&p| {
                game.obj(p).controller == active
                    && game.obj(p).tapped
                    && game.has_type(p, CardType::Creature)
                    && game.colors(p).contains(&Color::U)
            })
            .collect();
        if pool.is_empty() {
            break;
        }
        if !choose_use(game, d, active, "Pay {4} and untap a tapped blue creature under your control?")? {
            break;
        }
        let chosen = choose_cards(game, d, active, &pool, &pool, 1, 1, "")?;
        let Some(&p) = chosen.first() else {
            break;
        };
        if pay_mana(game, d, active, &cost) {
            if game.obj(p).zone == Zone::Battlefield {
                untap_permanent(game, p);
            }
        } else {
            break;
        }
    }
    Some(())
}
