//! Oversimplify: "Exile all creatures. Each player creates a 0/0 green and blue Fractal creature token and puts a
//! number of +1/+1 counters on it equal to the total power of creatures they controlled that were exiled this way."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("Oversimplify.OversimplifyEffect", apply).tokens(&["FractalToken"])];

/// Exiles all creatures, tracking total power per controller, then has each living player create a 0/0 Fractal token
/// and put that many +1/+1 counters on it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| !game.obj(p).phased_out && game.has_type(p, CardType::Creature))
        .collect();
    let mut totals = vec![0i32; game.seats()];
    for &c in &creatures {
        let ctrl = game.obj(c).controller;
        totals[ctrl] += game.power_toughness(c).0;
    }
    for c in creatures {
        if game.obj(c).zone == Zone::Battlefield {
            game.move_to(c, Zone::Exile);
        }
    }
    let Some(token) = cx.tokens.first() else {
        return Some(());
    };
    let mut order = Vec::new();
    let mut seat = you;
    for _ in 0..game.seats() {
        if !game.player(seat).lost && !order.contains(&seat) {
            order.push(seat);
        }
        seat = game.next_living_seat(seat);
        if order.contains(&seat) {
            break;
        }
    }
    let def = Arc::new(token.card());
    for p in order {
        let mut token_controller = p;
        let mut n = token_copies(game, p, &def) as i32;
        if n > 0 && cards::any_replacement(game, cards::EventType::CreateToken) {
            let mut ev = cards::Event {
                amount: n,
                target: Some(src),
                combat: def.is(CardType::Creature),
                ..cards::Event::new(cards::EventType::CreateToken, p)
            };
            if cards::replace_event(game, &mut ev, 0) {
                n = 0;
            } else {
                n = ev.amount.max(0);
                token_controller = ev.player;
            }
        }
        if n > 0 {
            token_image(game, token, src);
        }
        let mut created = Vec::new();
        for _ in 0..n {
            let token_def = made_token(game, token_controller, def.clone());
            let id = game.create_obj(token_def, token_controller, Zone::Library);
            let o = game.obj_mut(id);
            o.token = true;
            o.trigger_order = (1 << 32) + id.0 as u64;
            enter_battlefield(game, d, id, token_controller, false);
            if d.stopped() {
                return None;
            }
            if game.obj(id).zone == Zone::Battlefield {
                created.push(id);
            }
        }
        let counters = totals[p];
        if counters > 0 {
            for t in created {
                if game.obj(t).zone == Zone::Battlefield {
                    add_counters_by(game, t, "+1/+1", counters, Some(p));
                }
            }
        }
    }
    Some(())
}
