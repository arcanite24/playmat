//! Hew the Entwood: "Sacrifice any number of lands. Reveal the top X cards of your library, where X is the number
//! of lands sacrificed this way. Choose any number of artifact and/or land cards revealed this way. Put all nonland
//! cards chosen this way onto the battlefield, then put all land cards chosen this way onto the battlefield tapped,
//! then put the rest on the bottom of your library in a random order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HewTheEntwood.HewTheEntwoodEffect", apply)];

/// Sacrifices any number of lands, reveals that many top cards, puts chosen nonland artifact cards onto the
/// battlefield and chosen land cards onto the battlefield tapped, and puts the rest on the bottom in random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let rule = item_rule(game, cx.item);
    let lands: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.obj(p).controller == you && !game.obj(p).phased_out && game.has_type(p, CardType::Land))
        .collect();
    let to_sac = choose_cards(game, d, you, &lands, &lands, 0, usize::MAX, &rule)?;
    let mut count = 0usize;
    for land in to_sac {
        if game.obj(land).zone == Zone::Battlefield {
            sacrifice(game, land);
            if game.obj(land).zone != Zone::Battlefield {
                count += 1;
            }
        }
    }
    if count == 0 {
        return Some(());
    }
    let revealed: Vec<ObjId> = game.player(you).library.iter().take(count).copied().collect();
    if !revealed.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        let shown = revealed.iter().map(|c| (*c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed { source: cx.source_id(), zcc, paren: false, cards: shown });
    }
    let matching: Vec<ObjId> = revealed
        .iter()
        .copied()
        .filter(|&c| game.has_type(c, CardType::Artifact) || game.has_type(c, CardType::Land))
        .collect();
    let chosen = if !revealed.is_empty() {
        choose_cards(game, d, you, &revealed, &matching, 0, usize::MAX, &rule)?
    } else {
        Vec::new()
    };
    let nonlands: Vec<ObjId> =
        chosen.iter().copied().filter(|&c| !game.has_type(c, CardType::Land)).collect();
    let chosen_lands: Vec<ObjId> =
        chosen.iter().copied().filter(|&c| game.has_type(c, CardType::Land)).collect();
    if !nonlands.is_empty() && !put_cards(game, d, you, &nonlands, crate::card::PutCards::Battlefield) {
        return None;
    }
    if !chosen_lands.is_empty()
        && !put_cards(game, d, you, &chosen_lands, crate::card::PutCards::BattlefieldTapped)
    {
        return None;
    }
    let rest: Vec<ObjId> = revealed.into_iter().filter(|&c| game.obj(c).zone == Zone::Library).collect();
    if !rest.is_empty() && !put_cards(game, d, you, &rest, crate::card::PutCards::BottomRandom) {
        return None;
    }
    Some(())
}
