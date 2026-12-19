//! Worldfire: "Exile all permanents. Exile all cards from all hands and graveyards. Each player's life total
//! becomes 1."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Worldfire.WorldfireEffect", apply)];

/// Exiles all permanents, all cards from every player's hand and graveyard, and sets each player's life total to 1.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let permanents: Vec<ObjId> =
        game.battlefield.iter().copied().filter(|&id| !game.obj(id).phased_out).collect();
    for perm in permanents {
        if game.obj(perm).zone == Zone::Battlefield {
            game.move_to(perm, Zone::Exile);
        }
    }
    let seats = game.seats();
    for offset in 0..seats {
        let p = (you + offset) % seats;
        if game.player(p).lost {
            continue;
        }
        let hand = game.player(p).hand.clone();
        for c in hand {
            if game.obj(c).zone == Zone::Hand {
                game.move_to(c, Zone::Exile);
            }
        }
        let graveyard = game.player(p).graveyard.clone();
        for c in graveyard {
            if game.obj(c).zone == Zone::Graveyard {
                game.move_to(c, Zone::Exile);
            }
        }
        let old_life = game.player(p).life;
        if old_life < 1 {
            gain_life(game, p, 1 - old_life);
        } else if old_life > 1 {
            lose_life_by(game, p, old_life - 1, Some(src), false);
        }
    }
    Some(())
}
