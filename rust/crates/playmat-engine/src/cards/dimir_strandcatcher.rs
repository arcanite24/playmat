//! Dimir Strandcatcher: "Whenever you attack, surveil X, where X is the number of opponents being attacked.
//! At the beginning of each end step, if three or more cards were put into your graveyard from anywhere other than
//! the battlefield this turn, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("DimirStrandcatcher.DimirStrandcatcherEffect", apply),
    Handler::condition("DimirStrandcatcher.DimirStrandcatcherCondition", three_or_more_to_gy),
];

/// True if three or more cards owned by `you` were put into a graveyard from anywhere other than the battlefield this
/// turn (matching `DimirStrandcatcherWatcher`).
fn three_or_more_to_gy(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.watch
        .to_graveyard
        .iter()
        .filter(|&&(id, _, from_bf)| !from_bf && game.obj(id).owner == you)
        .count()
        >= 3
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let opponents = game.opponents_of(controller);
    let mut attacked = Vec::new();
    for g in &game.combat_groups {
        let (defender, is_pw) = if let Some((def, pw, _, _)) = g.left {
            (def, pw.is_some())
        } else {
            let o = game.obj(g.attacker);
            match o.attacking {
                Some(def) => (def, o.attacking_pw.is_some()),
                None => continue,
            }
        };
        if !is_pw && opponents.contains(&defender) && !attacked.contains(&defender) {
            attacked.push(defender);
        }
    }
    let count = attacked.len() as i32;
    let mut ev = cards::Event { amount: count, ..cards::Event::new(cards::EventType::Surveil, controller) };
    let replaced = cards::replace_event(game, &mut ev, 0);
    let amount = if replaced { 0 } else { ev.amount.max(0) };
    let cards: Vec<ObjId> = game.player(controller).library.iter().take(amount as usize).copied().collect();
    if !cards.is_empty() {
        let rule = item_rule(game, cx.item);
        let msg = if cards.len() == 1 {
            "Select card to PUT into your GRAVEYARD (Surveil)"
        } else {
            "Select cards to PUT into your GRAVEYARD (Surveil)"
        };
        game.set_card_prompt(msg, &cards);
        let yard = choose_cards(game, d, controller, &cards, &cards, 0, cards.len(), &rule);
        game.card_prompt = None;
        let yard = yard?;
        for c in &yard {
            game.move_to(*c, Zone::Graveyard);
        }
        let top: Vec<ObjId> = cards.iter().copied().filter(|c| !yard.contains(c)).collect();
        if !put_on_library(game, d, controller, &top, true, true) {
            return None;
        }
    }
    if amount >= 1 {
        scried(game, controller, amount, true);
    }
    Some(())
}
