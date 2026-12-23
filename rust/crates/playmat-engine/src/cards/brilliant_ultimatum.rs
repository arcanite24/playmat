//! Brilliant Ultimatum: "Exile the top five cards of your library. An opponent separates those cards into two piles.
//! You may play lands and cast spells from one of those piles. If you cast a spell this way, you cast it without paying
//! its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BrilliantUltimatum.BrilliantUltimatumEffect", apply)];

/// Exiles the top five cards of your library, has an opponent split them into two piles, reveals both piles, lets
/// you choose a pile, then lets you repeatedly play lands or cast spells for free from that pile.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let zcc = game.obj(src).zcc;
    let top: Vec<ObjId> = game.player(you).library.iter().take(5).copied().collect();
    let mut pile2 = Vec::new();
    for c in top {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            game.obj_mut(c).exiled_with = Some(cx.source);
            pile2.push(c);
        }
    }
    let opponents: Vec<Seat> = game.opponents_of(you);
    if opponents.is_empty() {
        return Some(());
    }
    // `TargetOpponent(true)` prompts even with one opponent.
    let opponent = loop {
        match ask(game, d, you, &Query::Target { players: opponents.clone(), objs: Vec::new(), required: true }) {
            Answer::Player(p) if opponents.contains(&p) => break p,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let pile1 = if pile2.is_empty() {
        Vec::new()
    } else {
        let chosen = choose_cards(game, d, opponent, &pile2, &pile2, 0, pile2.len(), "cards to put in the first pile")?;
        pile2.retain(|c| !chosen.contains(c));
        chosen
    };
    if !pile1.is_empty() {
        game.revealed.push(crate::state::Revealed {
            source: src,
            zcc,
            paren: false,
            cards: pile1.iter().map(|c| (*c, Zone::Exile)).collect(),
        });
    }
    if !pile2.is_empty() {
        game.revealed.push(crate::state::Revealed {
            source: src,
            zcc,
            paren: false,
            cards: pile2.iter().map(|c| (*c, Zone::Exile)).collect(),
        });
    }
    let pick_first = ask_choice_bool(
        game,
        d,
        you,
        "Which pile (play for free)?".into(),
        "Pile 1",
        "Pile 2",
    )?;
    let (pile_name, mut selected) = if pick_first { ("pile 1", pile1) } else { ("pile 2", pile2) };
    if log::kept(game) {
        log::inform(game, format!("{} chose {}.", log::player(you), pile_name));
    }
    let rule = item_rule(game, cx.item);
    let prompt = format!("Play a card for free from {pile_name}?");
    while !selected.is_empty() && choose_use(game, d, you, &prompt)? {
        let picked = choose_cards(game, d, you, &selected, &selected, 1, 1, &rule)?;
        let Some(&card) = picked.first() else { continue };
        if game.obj(card).zone != Zone::Exile {
            selected.retain(|c| *c != card);
            continue;
        }
        let played = if game.obj(card).is(CardType::Land) {
            if game.active == Some(you) && game.player(you).lands_played < lands_per_turn(game, you) {
                enter_battlefield(game, d, card, you, false);
                game.player_mut(you).lands_played += 1;
                note(game, EventKind::Land, Some(you), Some(card), None, 0);
                true
            } else {
                false
            }
        } else {
            cast_free(game, d, you, card)
        };
        if d.stopped() {
            return None;
        }
        if played {
            selected.retain(|c| *c != card);
        }
    }
    Some(())
}
