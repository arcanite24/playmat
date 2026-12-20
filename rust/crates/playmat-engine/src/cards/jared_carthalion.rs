//! Jared Carthalion: "+1: Create a 3/3 Kavu creature token with trample that's all colors. -3: Choose up to two
//! target creatures. For each of them, put a number of +1/+1 counters on it equal to the number of colors it is.
//! -6: Return target multicolored card from your graveyard to your hand. If that card was all colors, draw a card and
//! create two Treasure tokens."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("JaredCarthalion.JaredCarthalionBoostEffect", apply)];

/// For each targeted creature still on the battlefield, puts +1/+1 counters on it equal to the number of distinct
/// colors it is.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    for target in cx.objs(0) {
        if game.obj(target).zone != Zone::Battlefield {
            continue;
        }
        let cols = game.colors(target);
        let count = Color::ALL.iter().filter(|c| cols.contains(c)).count() as i32;
        if count > 0 {
            add_counters_by(game, target, "+1/+1", count, Some(you));
        }
    }
    Some(())
}
