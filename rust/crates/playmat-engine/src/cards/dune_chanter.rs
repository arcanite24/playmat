//! Dune Chanter: "Reach. Lands you control and land cards you own that aren't on the battlefield are Deserts in
//! addition to their other types. Lands you control have '{T}: Add one mana of any color.' {T}: Mill two cards.
//! You gain 1 life for each land card milled this way."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::continuous(
        "DuneChanter.DuneChanterContinuousEffect",
        is_your_land,
        Layer::Type(add_desert),
    )
    .in_any_zone(),
    Handler::effect("DuneChanter.DuneChanterEffect", mill_two_gain_life),
];

fn is_your_land(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    if o.zone == Zone::Battlefield {
        o.controller == cx.controller && game.has_type(id, CardType::Land)
    } else {
        o.owner == cx.controller && o.def.is(CardType::Land)
    }
}

fn add_desert(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<String> {
    vec!["Desert".into()]
}

fn mill_two_gain_life(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let count = game.player(you).library.len().min(2);
    let cards: Vec<ObjId> = game.player(you).library.iter().take(count).copied().collect();
    let mut lands = 0i32;
    for card in cards {
        let is_land = game.has_type(card, CardType::Land);
        game.move_to(card, Zone::Graveyard);
        if is_land && game.obj(card).zone == Zone::Graveyard {
            lands += 1;
        }
    }
    if lands > 0 {
        gain_life(game, you, lands);
    }
    Some(())
}
