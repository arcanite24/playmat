//! Kindred Summons: "Choose a creature type. Reveal cards from the top of your library until you reveal X creature
//! cards of the chosen type, where X is the number of creatures you control of that type. Put those cards onto the
//! battlefield, then shuffle the rest of the revealed cards into your library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KindredSummons.KindredSummonsEffect", apply)];

/// Reveals cards from the top of the controller's library until X creature cards of the chosen type are found (where
/// X is the number of creatures of that type the controller controls), puts them onto the battlefield, and shuffles
/// the library if any other cards were revealed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, src_zcc) = cx.source;
    let chosen = match game.obj(src).chosen_type.clone() {
        Some(t) => t,
        None => {
            let q = Query::Choice { message: "Choose a creature type".into(), choices: Vec::new() };
            let t = loop {
                match ask(game, d, you, &q) {
                    Answer::Text(t) => break t,
                    Answer::Stop => return None,
                    _ => {}
                }
                if d.stopped() {
                    return None;
                }
            };
            game.obj_mut(src).chosen_type = Some(t.clone());
            t
        }
    };
    let count = game
        .battlefield
        .iter()
        .filter(|&&o| {
            game.obj(o).controller == you && game.has_type(o, CardType::Creature) && game.has_subtype(o, &chosen)
        })
        .count();
    if count == 0 {
        if log::kept(game) {
            let line = format!(
                "There are 0 creature cards of the chosen type in {}'s library.",
                log::player(you)
            );
            log::inform(game, line);
        }
        return Some(());
    }
    let library_snapshot = game.player(you).library.clone();
    let mut revealed = Vec::new();
    let mut matched = Vec::new();
    let mut has_others = false;
    for card in library_snapshot {
        revealed.push((card, Zone::Library));
        if game.has_type(card, CardType::Creature) && game.has_subtype(card, &chosen) {
            matched.push(card);
            if matched.len() == count {
                break;
            }
        } else {
            has_others = true;
        }
    }
    if !revealed.is_empty() {
        game.revealed.push(crate::state::Revealed {
            source: src,
            zcc: src_zcc,
            paren: false,
            cards: revealed,
        });
    }
    if !matched.is_empty() && !put_cards(game, d, you, &matched, crate::card::PutCards::Battlefield) {
        return None;
    }
    if has_others {
        let mut library = std::mem::take(&mut game.player_mut(you).library);
        game.rng.shuffle(&mut library);
        game.player_mut(you).library = library;
    }
    Some(())
}
