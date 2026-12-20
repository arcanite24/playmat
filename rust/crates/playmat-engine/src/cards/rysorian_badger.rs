//! Rysorian Badger: "Whenever Rysorian Badger attacks and isn't blocked, you may exile up to two target creature cards
//! from defending player's graveyard. If you do, you gain 1 life for each card exiled this way and Rysorian Badger
//! assigns no combat damage this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RysorianBadger.RysorianBadgerEffect", apply)];

/// Exiles the targeted creature cards from the defending player's graveyard, gains 1 life per card exiled this way,
/// and prevents Rysorian Badger from assigning combat damage this turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let targets = cx.objs(0);
    let mut moved = Vec::new();
    for c in targets {
        if game.obj(c).zone == Zone::Graveyard {
            game.move_to(c, Zone::Exile);
            moved.push(c);
        }
    }
    let exiled_count = moved.iter().filter(|&&c| game.obj(c).zone == Zone::Exile).count() as i32;
    if exiled_count > 0 {
        gain_life(game, you, exiled_count);
    }
    game.no_combat_damage.push((cx.source.0, cx.source.1, false));
    Some(())
}
