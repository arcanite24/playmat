//! Dawnbreak Reclaimer: "At the beginning of your end step, choose a creature card in an opponent's graveyard, then
//! that player chooses a creature card in your graveyard. You may return those cards to the battlefield under their
//! owners' control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DawnbreakReclaimer.DawnbreakReclaimerEffect", apply)];

/// Controller chooses a creature card in an opponent's graveyard (or an opponent if none exist), then that opponent
/// chooses a creature card in the controller's graveyard. Controller may return the chosen cards under their owners'
/// control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let opp_creatures: Vec<ObjId> = game
        .opponents_of(you)
        .into_iter()
        .flat_map(|opp| game.player(opp).graveyard.iter().copied())
        .filter(|&c| game.obj(c).def.is(CardType::Creature))
        .collect();
    let mut opp_card: Option<ObjId> = None;
    let mut opponent: Option<Seat> = None;
    if !opp_creatures.is_empty() {
        let chosen = choose_cards(game, d, you, &opp_creatures, &opp_creatures, 1, 1, "")?;
        if let Some(&card) = chosen.first() {
            opp_card = Some(card);
            let owner = game.obj(card).owner;
            opponent = Some(owner);
            if log::kept(game) {
                let line = format!(
                    "{}: {} has chosen {} of {}",
                    log::object(game, src),
                    log::player(you),
                    log::object(game, card),
                    log::player(owner)
                );
                log::inform(game, line);
            }
        }
    }
    if opponent.is_none() {
        let chosen = choose_target(game, d, you, &crate::card::TargetDef::TargetOpponent, Some(src), "", false);
        if d.stopped() {
            return None;
        }
        if let Some(Target::Player(p)) = chosen.and_then(|c| c.first().copied()) {
            opponent = Some(p);
            if log::kept(game) {
                let line = format!(
                    "{}: {} has chosen {} to select a creature card from their graveyard",
                    log::object(game, src),
                    log::player(you),
                    log::player(p)
                );
                log::inform(game, line);
            }
        }
    }
    let Some(opp) = opponent else { return Some(()) };
    let your_creatures: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| game.obj(c).def.is(CardType::Creature))
        .collect();
    let mut your_card: Option<ObjId> = None;
    if !your_creatures.is_empty() {
        let chosen = choose_cards(game, d, opp, &your_creatures, &your_creatures, 1, 1, "")?;
        if let Some(&card) = chosen.first() {
            your_card = Some(card);
            if log::kept(game) {
                let line = format!(
                    "{}: {} has chosen {} of {}",
                    log::object(game, src),
                    log::player(opp),
                    log::object(game, card),
                    log::player(you)
                );
                log::inform(game, line);
            }
        }
    }
    let mut cards: Vec<ObjId> = Vec::new();
    if let Some(c) = opp_card {
        cards.push(c);
    }
    if let Some(c) = your_card {
        cards.push(c);
    }
    if cards.is_empty() {
        return Some(());
    }
    if choose_use(game, d, you, "Return those cards to the battlefield under their owners' control?")? {
        for card in cards {
            if game.obj(card).zone == Zone::Graveyard {
                let owner = game.obj(card).owner;
                put_onto_battlefield(game, d, card, owner);
            }
        }
    }
    Some(())
}
