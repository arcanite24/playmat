//! Guided Passage: "Reveal the cards in your library. An opponent chooses from among them a creature card, a land
//! card, and a noncreature, nonland card. You put the chosen cards into your hand. Then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GuidedPassage.GuidedPassageEffect", apply)];

/// Reveals the controller's library, has an opponent choose a creature card, a land card, and a noncreature nonland
/// card from among them, puts the chosen cards into the controller's hand, then shuffles the library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let lib: Vec<ObjId> = game.player(you).library.clone();
    if lib.is_empty() {
        let mut library = game.player(you).library.clone();
        game.rng.shuffle(&mut library);
        game.player_mut(you).library = library;
        return Some(());
    }
    let zcc = game.obj(src).zcc;
    game.revealed.push(crate::state::Revealed {
        source: src,
        zcc,
        paren: false,
        cards: lib.iter().map(|&c| (c, Zone::Library)).collect(),
    });

    let opponents = game.opponents_of(you);
    let opponent = match opponents[..] {
        [] => return Some(()),
        [p] => p,
        _ => match ask(game, d, you, &Query::Target { players: opponents.clone(), objs: Vec::new(), required: true }) {
            Answer::Player(p) if opponents.contains(&p) => p,
            Answer::Stop => return None,
            _ => opponents[0],
        },
    };

    let rule = item_rule(game, cx.item);
    let creatures: Vec<ObjId> =
        lib.iter().copied().filter(|&c| game.has_type(c, CardType::Creature)).collect();
    let lands: Vec<ObjId> = lib.iter().copied().filter(|&c| game.has_type(c, CardType::Land)).collect();
    let non_cl: Vec<ObjId> = lib
        .iter()
        .copied()
        .filter(|&c| !game.has_type(c, CardType::Creature) && !game.has_type(c, CardType::Land))
        .collect();

    let mut to_hand: Vec<ObjId> = Vec::new();
    for pool in [creatures, lands, non_cl] {
        if !pool.is_empty() {
            let picked = choose_cards(game, d, opponent, &lib, &pool, 1, 1, &rule)?;
            if let Some(&c) = picked.first() {
                if !to_hand.contains(&c) {
                    to_hand.push(c);
                }
            }
        }
    }

    for c in to_hand {
        if game.obj(c).zone == Zone::Library {
            game.move_to(c, Zone::Hand);
        }
    }
    let mut library = game.player(you).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
