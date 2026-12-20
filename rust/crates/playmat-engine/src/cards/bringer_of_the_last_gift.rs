//! Bringer of the Last Gift: "When Bringer of the Last Gift enters the battlefield, if you cast it, each player
//! sacrifices all other creatures they control. Then each player returns all creature cards from their graveyard that
//! weren't put there this way to the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BringerOfTheLastGift.BringerOfTheLastGiftEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let me = cx.source_id();
    let seats = game.seats();
    let mut to_sacrifice: Vec<ObjId> = Vec::new();
    for k in 0..seats {
        let p = (you + k) % seats;
        if game.player(p).lost {
            continue;
        }
        to_sacrifice.extend(
            game.battlefield
                .iter()
                .copied()
                .filter(|o| *o != me && game.obj(*o).controller == p && game.has_type(*o, CardType::Creature)),
        );
    }
    let mut not_returned: Vec<ObjId> = Vec::new();
    for o in to_sacrifice {
        if game.obj(o).zone == Zone::Battlefield {
            sacrifice(game, o);
            not_returned.push(o);
        }
    }
    let mut to_return: Vec<(ObjId, Seat)> = Vec::new();
    for k in 0..seats {
        let p = (you + k) % seats;
        if game.player(p).lost {
            continue;
        }
        for c in game.player(p).graveyard.clone() {
            if game.obj(c).def.is(CardType::Creature) && !not_returned.contains(&c) {
                to_return.push((c, p));
            }
        }
    }
    if to_return.is_empty() {
        return Some(());
    }
    let cards: Vec<ObjId> = to_return.iter().map(|(c, _)| *c).collect();
    game.entering_together = cards;
    for (c, p) in to_return {
        if game.obj(c).zone == Zone::Graveyard {
            enter_battlefield(game, d, c, p, false);
        }
    }
    game.entering_together.clear();
    (!d.stopped()).then_some(())
}
