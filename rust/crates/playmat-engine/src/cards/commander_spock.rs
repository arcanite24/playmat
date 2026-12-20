//! Commander Spock: "Strange new worlds: Whenever Commander Spock enters or attacks, reveal the top card of your
//! library. You may cast that card without paying its mana cost if that spell's mana value is equal to or less than
//! the number of differently named lands you control. If it's a land card, you may put it onto the battlefield
//! tapped. If that card is still on top of your library, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CommanderSpock.CommanderSpockEffect", apply)];

/// Counts distinct non-empty names among lands `you` control.
fn differently_named_lands(game: &Game, you: Seat) -> i32 {
    let mut names: Vec<&str> = game
        .battlefield
        .iter()
        .filter(|o| game.obj(**o).controller == you && game.has_type(**o, CardType::Land))
        .map(|o| game.obj(*o).name())
        .filter(|n| !n.is_empty())
        .collect();
    names.sort_unstable();
    names.dedup();
    names.len() as i32
}

/// Reveals the top card of your library; lets you cast it free if nonland with MV at most distinct land names you
/// control, else lets you put a land onto the battlefield tapped, else draws a card.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(&card) = game.player(you).library.first() else {
        return Some(());
    };
    let src_zcc = game.obj(cx.source_id()).zcc;
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc: src_zcc,
        paren: false,
        cards: vec![(card, Zone::Library)],
    });
    let max_mv = differently_named_lands(game, you);
    let filter = Filter(vec![
        Pred::Not { x: Box::new(Pred::Type { t: CardType::Land }) },
        Pred::Mv { cmp: crate::card::Cmp::FewerThan, n: max_mv + 1 },
    ]);
    let card_zcc = game.obj(card).zcc;
    if !cast_one_for_free_from(game, d, you, cx.source_id(), &filter, &[card]) {
        return None;
    }
    if game.obj(card).zone != Zone::Library || game.obj(card).zcc != card_zcc {
        return Some(());
    }
    if game.obj(card).is(CardType::Land) {
        let prompt = format!("Put {} onto the battlefield tapped?", log::object(game, card));
        if choose_use(game, d, you, &prompt)? {
            if !put_cards(game, d, you, &[card], crate::card::PutCards::BattlefieldTapped) {
                return None;
            }
            if game.obj(card).zone == Zone::Battlefield {
                return Some(());
            }
        }
    }
    draw(game, you, 1);
    Some(())
}
