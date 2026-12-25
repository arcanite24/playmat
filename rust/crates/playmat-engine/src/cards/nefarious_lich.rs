//! Nefarious Lich: "If damage would be dealt to you, exile that many cards from your graveyard instead. If you
//! can't, you lose the game. If you would gain life, draw that many cards instead."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::replacement_d(
        "NefariousLich.NefariousLichDamageReplacementEffect",
        &[EventType::DamagePlayer],
        damage_applies,
        damage_replace,
    ),
    Handler::replacement_d(
        "NefariousLich.NefariousLichLifeGainReplacementEffect",
        &[EventType::GainLife],
        life_applies,
        life_replace,
    ),
];

fn damage_applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller && ev.amount > 0
}

fn damage_replace(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, ev: &mut Event) -> Option<bool> {
    let need = ev.amount as usize;
    let gy = game.player(cx.controller).graveyard.clone();
    if gy.len() < need {
        game.player_mut(cx.controller).lost = true;
        return Some(true);
    }
    let chosen = if gy.len() == need {
        gy
    } else {
        choose_cards(
            game,
            d,
            cx.controller,
            &gy,
            &gy,
            need,
            need,
            "cards from your graveyard to exile",
        )?
    };
    for card in chosen {
        if game.obj(card).zone == Zone::Graveyard {
            game.move_to(card, Zone::Exile);
        }
    }
    Some(true)
}

fn life_applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller && ev.amount > 0
}

fn life_replace(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, ev: &mut Event) -> Option<bool> {
    let n = ev.amount.max(0) as usize;
    for _ in 0..n {
        draw_one_d(game, Some(d), cx.controller, &[]);
        if d.stopped() {
            return None;
        }
    }
    Some(true)
}
