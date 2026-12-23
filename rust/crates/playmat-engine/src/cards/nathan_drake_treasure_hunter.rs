//! Nathan Drake, Treasure Hunter: "First strike. You may spend mana as though it were mana of any color to cast
//! spells you don't own or to activate abilities of permanents you control but don't own. Whenever Nathan Drake
//! attacks, exile the top card of each player's library. You may cast a spell from among those cards."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::as_though(
        "NathanDrakeTreasureHunter.NathanDrakeTreasureHunterManaEffect",
        AsThough::SpendManaAsAnyColor(not_owned),
    ),
    Handler::effect("NathanDrakeTreasureHunter.NathanDrakeTreasureHunterCastEffect", exile_and_cast),
];

/// Allows spending mana as though it were any color for spells or permanents you don't own.
fn not_owned(game: &Game, _cx: &StaticCx, seat: Seat, id: ObjId) -> bool {
    game.obj(id).owner != seat
}

/// Exiles the top card of each player's library and lets you cast up to one spell from among them.
fn exile_and_cast(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut exiled: Vec<ObjId> = Vec::new();
    for i in 0..seats {
        let p = (you + i) % seats;
        if game.player(p).lost {
            continue;
        }
        if let Some(top) = game.player(p).library.first().copied() {
            game.move_to(top, Zone::Exile);
            if game.obj(top).zone == Zone::Exile {
                exiled.push(top);
            }
        }
    }
    if exiled.is_empty() {
        return Some(());
    }
    let prev_any_time = game.any_time.replace(true);
    let options: Vec<ObjId> = exiled
        .into_iter()
        .filter(|&c| {
            let def = game.obj(c).def.clone();
            !def.is(CardType::Land) && castable(game, you, c, &def)
        })
        .collect();
    if options.is_empty() {
        game.any_time.set(prev_any_time);
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &options, &options, 0, 1, "spell to cast");
    let Some(chosen) = chosen else {
        game.any_time.set(prev_any_time);
        return None;
    };
    if let Some(&card) = chosen.first() {
        if game.obj(card).zone == Zone::Exile {
            let before = game.clone();
            if !cast(game, d, you, card) {
                *game = before;
            }
        }
    }
    game.any_time.set(prev_any_time);
    Some(())
}
