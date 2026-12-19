//! Expert-Level Safe: "{1}, {T}: You and target opponent each secretly choose 1, 2, or 3. Then those choices are
//! revealed. If they match, sacrifice Expert-Level Safe and put all cards exiled with it into their owners' hands.
//! Otherwise, exile the top card of your library face down."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ExpertLevelSafe.ExpertLevelSafeEffect", apply)];

/// Prompts controller and target opponent for 1-3; on match sacrifices and returns exiled cards, else exiles top card.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let (src, zcc) = cx.source;
    let ask_num = |game: &mut Game, d: &mut dyn Decider, seat: Seat| -> Option<i32> {
        loop {
            match ask(game, d, seat, &Query::Amount { min: 1, max: 3 }) {
                Answer::Int(n) => return Some(n.clamp(1, 3)),
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        }
    };
    let your_choice = ask_num(game, d, you)?;
    let opp_choice = ask_num(game, d, opp)?;
    if log::kept(game) {
        log::inform(game, format!("{} chose {your_choice}", log::player(you)));
        log::inform(game, format!("{} chose {opp_choice}", log::player(opp)));
    }
    if your_choice == opp_choice {
        if cx.source_on_battlefield(game) {
            sacrifice(game, src);
        }
        return_from_exile_for_source(game, d, cx.source, "hand");
        if d.stopped() {
            return None;
        }
        return Some(());
    }
    if let Some(&card) = game.player(you).library.first() {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            let ob = game.obj_mut(card);
            ob.exiled_face_down = true;
            ob.exiled_with = Some((src, zcc));
            game.exiled_for_source.push((src, zcc, card));
        }
    }
    Some(())
}
