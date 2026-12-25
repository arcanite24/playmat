//! Worms of the Earth: "Players can't play lands. Lands can't enter the battlefield. At the beginning of each
//! upkeep, any player may sacrifice two lands or have Worms of the Earth deal 5 damage to that player. If a player
//! does either, destroy Worms of the Earth."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::rule("WormsOfTheEarth.WormsOfTheEarthPlayEffect", Rule::CantPlayLands(always_cant_play)),
    Handler::replacement(
        "WormsOfTheEarth.WormsOfTheEarthEnterEffect",
        &[EventType::ZoneChange],
        land_entering,
        prevent_entry,
    ),
    Handler::effect("WormsOfTheEarth.WormsOfTheEarthDestroyEffect", destroy_choice),
];

fn always_cant_play(_game: &Game, _cx: &StaticCx, _seat: Seat) -> bool {
    true
}

fn land_entering(game: &Game, _cx: &StaticCx, ev: &Event) -> bool {
    ev.to == Some(Zone::Battlefield)
        && ev.target.is_some_and(|id| game.has_type(id, CardType::Land))
}

fn prevent_entry(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.to = ev.from;
    true
}

/// Starting with the controller, each player may choose to sacrifice two lands or take 5 damage to destroy this
/// enchantment.
fn destroy_choice(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let src_name = game.obj(src).name().to_string();
    let seats = game.seats();
    for k in 0..seats {
        let p = (you + k) % seats;
        if game.player(p).lost {
            continue;
        }
        let msg = format!(
            "Do you want to destroy {src_name}? (sacrifice two lands or have it deal 5 damage to you)"
        );
        if !choose_use(game, d, p, &msg)? {
            continue;
        }
        let lands: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| !game.obj(id).phased_out && game.obj(id).controller == p && game.has_type(id, CardType::Land))
            .collect();
        let mut sacrificed = false;
        if lands.len() >= 2
            && choose_use(
                game,
                d,
                p,
                "Will you sacrifice two lands? (otherwise you'll be dealt 5 damage)",
            )?
        {
            let chosen = choose_cards(game, d, p, &lands, &lands, 2, 2, "two lands to sacrifice")?;
            if chosen.len() == 2 {
                for land in chosen {
                    sacrifice(game, land);
                }
                sacrificed = true;
            }
        }
        if !sacrificed {
            deal_damage(game, src, Target::Player(p), 5, false);
        }
        if cx.source_on_battlefield(game) {
            destroy(game, src);
        }
        break;
    }
    Some(())
}
