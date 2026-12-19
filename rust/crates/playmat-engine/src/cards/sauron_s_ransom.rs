//! Sauron's Ransom: "Choose an opponent. They look at the top four cards of your library and separate them into a
//! face-down pile and a face-up pile. Put one pile into your hand and the other into your graveyard. The Ring tempts
//! you."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SauronsRansom.SauronsRansomEffect", apply)];

/// Has the controller choose an opponent to split the top four cards of the controller's library into a face-down
/// pile and a revealed face-up pile; the controller picks one pile for their hand and puts the other in their
/// graveyard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let opps = game.opponents_of(you);
    if opps.is_empty() {
        return Some(());
    }
    let q = Query::Target { players: opps.clone(), objs: Vec::new(), required: true };
    let opponent = loop {
        match ask(game, d, you, &q) {
            Answer::Player(p) if opps.contains(&p) => break p,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let cards: Vec<ObjId> = game.player(you).library.iter().take(4).copied().collect();
    let rule = item_rule(game, cx.item);
    let face_down = if cards.is_empty() {
        Vec::new()
    } else {
        choose_cards(game, d, opponent, &cards, &cards, 0, usize::MAX, &rule)?
    };
    let face_up: Vec<ObjId> = cards.iter().copied().filter(|c| !face_down.contains(c)).collect();
    if !face_up.is_empty() {
        let zcc = game.obj(src).zcc;
        let shown = face_up.iter().map(|c| (*c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards: shown });
    }
    if log::kept(game) {
        log::inform(
            game,
            format!("{} puts {} card(s) into the face-down pile.", log::player(opponent), face_down.len()),
        );
    }
    let pick_face_down = choose_use(game, d, you, "Choose a pile to put in your hand.")?;
    let (to_hand, to_gy) = if pick_face_down { (face_down, face_up) } else { (face_up, face_down) };
    for c in to_hand {
        game.move_to(c, Zone::Hand);
    }
    for c in to_gy {
        game.move_to(c, Zone::Graveyard);
    }
    Some(())
}
