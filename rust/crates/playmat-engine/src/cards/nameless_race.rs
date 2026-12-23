//! Nameless Race: "Trample. As Nameless Race enters, pay any amount of life. The amount you pay can't be more
//! than the total number of white nontoken permanents your opponents control plus the total number of white cards
//! in their graveyards. Nameless Race's power and toughness are each equal to the life paid as it entered."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "NamelessRace.NamelessRaceEffect",
    &[EventType::EntersBattlefield],
    applies,
    replace_d,
)];

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::EntersBattlefield && ev.target == Some(cx.source)
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, _ev: &mut Event) -> Option<bool> {
    let you = cx.controller;
    let src = cx.source;
    let permanents: i32 = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| {
            let obj = game.obj(o);
            obj.controller != you && !obj.token && game.colors(o).contains(&Color::W)
        })
        .count() as i32;
    let gy_cards: i32 = (0..game.seats())
        .filter(|&s| s != you)
        .flat_map(|s| game.player(s).graveyard.iter().copied())
        .filter(|&c| game.colors(c).contains(&Color::W))
        .count() as i32;
    let max_amount = (permanents + gy_cards).min(game.player(you).life.max(0));
    let pay_amount = if max_amount <= 0 {
        0
    } else {
        let q = Query::Amount { min: 0, max: max_amount };
        loop {
            match ask(game, d, you, &q) {
                Answer::Int(n) if (0..=max_amount).contains(&n) => break n,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        }
    };
    if pay_amount > 0 {
        lose_life(game, you, pay_amount);
    }
    let ts = game.timestamp();
    let o = game.obj_mut(src);
    o.base_pt = Some((pay_amount, pay_amount));
    o.base_pt_at = ts;
    o.add_info("life paid", &format!("Life paid: {pay_amount}"));
    Some(false)
}
