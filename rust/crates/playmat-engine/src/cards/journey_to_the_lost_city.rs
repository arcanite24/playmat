//! Journey to the Lost City: "At the beginning of your upkeep, exile the top four cards of your library, then roll
//! a d20. 1-9 | You may put a land card from among those cards onto the battlefield. 10-19 | Create a 2/2 green Wolf
//! creature token, then put a +1/+1 counter on it for each creature card among those cards. 20 | Put all permanent
//! cards exiled with Journey to the Lost City onto the battlefield, then sacrifice it."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("JourneyToTheLostCity.JourneyToTheLostCityEffect", apply).tokens(&["WolfToken"]),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let mut exiled = Vec::new();
    for _ in 0..4 {
        let Some(&top) = game.player(you).library.first() else { break };
        game.move_to(top, Zone::Exile);
        if game.obj(top).zone == Zone::Exile {
            game.obj_mut(top).exiled_with = Some((src, zcc));
            game.exiled_for_source.push((src, zcc, top));
            exiled.push(top);
        }
    }
    let mut rolls = 1i32;
    if cards::any_replacement(game, cards::EventType::RollDice) {
        let mut ev = cards::Event {
            amount: 1,
            source: Some(src),
            ..cards::Event::new(cards::EventType::RollDice, you)
        };
        if cards::replace_event(game, &mut ev, 0) {
            return Some(());
        }
        rolls = ev.amount.max(1);
    }
    let mut result = 0i32;
    for _ in 0..rolls {
        result = result.max(game.rng.next_int_bound(20) + 1);
    }
    let sources = game.trigger_sources();
    let fired = game.triggers(sources, |_, _, seat, t| match t {
        Trigger::OneOrMoreDiceRolled { who } => Game::whose(who, seat, you),
        _ => false,
    });
    for mut t in fired {
        t.x = result;
        game.pending.push(t);
    }
    if result <= 9 {
        let lands: Vec<ObjId> = exiled
            .iter()
            .copied()
            .filter(|&c| game.obj(c).zone == Zone::Exile && game.has_type(c, CardType::Land))
            .collect();
        if !lands.is_empty() {
            let chosen = choose_cards(game, d, you, &lands, &lands, 0, 1, "land card to put onto the battlefield")?;
            if let Some(&land) = chosen.first() {
                put_onto_battlefield(game, d, land, you);
            }
        }
    } else if result <= 19 {
        let creatures = exiled.iter().filter(|&&c| game.has_type(c, CardType::Creature)).count() as i32;
        if let Some(tok) = cx.tokens.first() {
            let before = game.battlefield.len();
            cx.create_tokens(game, d, tok, 1);
            if creatures > 0 {
                let created: Vec<ObjId> = game.battlefield[before..].to_vec();
                for id in created {
                    add_counters_by(game, id, "+1/+1", creatures, Some(you));
                }
            }
        }
    } else if result == 20 {
        let perms: Vec<ObjId> = game
            .exiled_for_source
            .iter()
            .filter(|&&(s, z, c)| {
                s == src && z == zcc && game.obj(c).zone == Zone::Exile && game.obj(c).def.is_permanent_card()
            })
            .map(|&(_, _, c)| c)
            .collect();
        for c in perms {
            put_onto_battlefield(game, d, c, you);
        }
        if cx.source_on_battlefield(game) {
            sacrifice(game, src);
        }
    }
    Some(())
}
