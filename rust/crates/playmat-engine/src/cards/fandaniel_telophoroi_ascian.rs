//! Fandaniel, Telophoroi Ascian: "At the beginning of your end step, each opponent may sacrifice a nontoken creature
//! of their choice. Each opponent who doesn't loses 2 life for each instant and sorcery card in your graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FandanielTelophoroiAscian.FandanielTelophoroiAscianEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let mut losers: Vec<Seat> = Vec::new();
    let mut to_sacrifice: Vec<ObjId> = Vec::new();
    for opp in game.opponents_of(controller) {
        losers.push(opp);
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&p| {
                game.obj(p).controller == opp && game.has_type(p, CardType::Creature) && !game.obj(p).token
            })
            .collect();
        if creatures.is_empty() {
            continue;
        }
        let chosen = choose_cards(game, d, opp, &creatures, &creatures, 0, 1, "sacrifice")?;
        if let Some(&perm) = chosen.first() {
            to_sacrifice.push(perm);
        }
    }
    for perm in to_sacrifice {
        if game.obj(perm).zone == Zone::Battlefield && !game.obj(perm).phased_out {
            let ctrl = game.obj(perm).controller;
            sacrifice(game, perm);
            if game.obj(perm).zone != Zone::Battlefield {
                losers.retain(|&s| s != ctrl);
            }
        }
    }
    let count = 2
        * game
            .player(controller)
            .graveyard
            .iter()
            .filter(|&&c| {
                let def = &game.obj(c).def;
                def.is(CardType::Instant) || def.is(CardType::Sorcery)
            })
            .count() as i32;
    if count < 1 {
        return Some(());
    }
    for opp in losers {
        lose_life_by(game, opp, count, Some(cx.source_id()), false);
    }
    Some(())
}
