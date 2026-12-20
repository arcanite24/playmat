//! Ziatora's Envoy: "Trample. Whenever Ziatora's Envoy deals combat damage to a player, look at the top card of your
//! library. You may play a land from the top of your library or cast a spell with mana value less than or equal to the
//! damage dealt from the top of your library without paying its mana cost. If you don't, put that card into your hand.
//! Blitz {2}{B}{R}{G}."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ZiatorasEnvoy.ZiatorasEnvoyEffect", apply)];

/// Looks at the top card of your library; lets you play it if it (or its MDFC back face) is a land and you can play a
/// land, or cast a nonland face with mana value at most the combat damage dealt without paying its mana cost; otherwise
/// puts the card into your hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(&card) = game.player(you).library.first() else { return Some(()) };
    let zcc = game.obj(cx.source_id()).zcc;
    game.looked_at.push(crate::state::LookedAt {
        viewer: you,
        source: cx.source_id(),
        zcc,
        bare: false,
        cards: vec![card],
    });
    if game.active == Some(you)
        && game.player(you).lands_played < lands_per_turn(game, you)
        && !cant_play_lands(game, you)
    {
        let full = game.obj(card).def.clone();
        let front_land = full.is(CardType::Land);
        let back_land = full.back.as_ref().filter(|b| b.is(CardType::Land)).cloned();
        if front_land || back_land.is_some() {
            let message = format!("Play {} as a land?", full.name);
            if choose_use(game, d, you, &message)? {
                let play_back = match (front_land, back_land.as_ref()) {
                    (false, Some(_)) => true,
                    (true, Some(back)) => {
                        let choices = vec![full.name.clone(), back.name.clone()];
                        let q = Query::Choice { message: "Choose which land to play ".into(), choices };
                        loop {
                            match ask(game, d, you, &q) {
                                Answer::Text(t) if t == full.name => break false,
                                Answer::Text(t) if t == back.name => break true,
                                Answer::Stop => return None,
                                _ => {}
                            }
                            if d.stopped() {
                                return None;
                            }
                        }
                    }
                    _ => false,
                };
                if play_back {
                    if let Some(back) = back_land {
                        let o = game.obj_mut(card);
                        o.front = Some(full);
                        o.def = back;
                    }
                }
                enter_battlefield(game, d, card, you, false);
                game.player_mut(you).lands_played += 1;
                note(game, EventKind::Land, Some(you), Some(card), None, 0);
                if d.stopped() {
                    return None;
                }
            }
        }
    }
    if game.obj(card).zone != Zone::Library {
        return Some(());
    }
    let damage = cx.item.x;
    let full = game.obj(card).def.clone();
    let front_ok = !full.is(CardType::Land) && (full.mana_value() as i32) <= damage;
    let back_ok = full
        .back
        .as_ref()
        .filter(|b| !b.is(CardType::Land) && (b.mana_value() as i32) <= damage)
        .cloned();
    if front_ok || back_ok.is_some() {
        let message = format!("Cast spell without paying its mana cost ({})?", log::object(game, card));
        if choose_use(game, d, you, &message)? {
            match (front_ok, back_ok) {
                (true, Some(_)) => {
                    cast_free_face(game, d, you, card);
                }
                (true, None) => {
                    cast_free(game, d, you, card);
                }
                (false, Some(back)) => {
                    let before = game.clone();
                    let o = game.obj_mut(card);
                    o.front = Some(full);
                    o.def = back;
                    if !cast_free(game, d, you, card) {
                        *game = before;
                    }
                }
                (false, None) => {}
            }
            if d.stopped() {
                return None;
            }
        }
    }
    if game.obj(card).zone == Zone::Library {
        game.move_to(card, Zone::Hand);
    }
    Some(())
}
