//! Hurkyl, Master Wizard: "At the beginning of your end step, if you've cast a noncreature spell this turn, reveal the
//! top five cards of your library. For each card type among noncreature spells you've cast this turn, you may put a
//! card of that type from among the revealed cards into your hand. Put the rest on the bottom of your library in a
//! random order."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("HurkylMasterWizard.HurkylMasterWizardCondition", cast_noncreature),
    Handler::effect("HurkylMasterWizard.HurkylMasterWizardEffect", apply),
];

/// `HurkylMasterWizardCondition`: true if you have cast a noncreature spell this turn.
fn cast_noncreature(game: &Game, you: Seat, _: ObjId) -> bool {
    game.watch.spells.iter().any(|s| s.caster == you && !s.creature)
}

/// Checks whether each card in `cards` can be assigned a distinct card type from `allowed` (`CardTypeAssignment`).
fn can_assign(game: &Game, cards: &[ObjId], allowed: &[CardType]) -> bool {
    let roles: Vec<Vec<CardType>> = cards
        .iter()
        .map(|c| game.obj(*c).def.types.iter().copied().filter(|t| allowed.contains(t)).collect())
        .collect();
    if roles.iter().any(Vec::is_empty) {
        return false;
    }
    fn augment(
        i: usize,
        roles: &[Vec<CardType>],
        owners: &mut Vec<(CardType, usize)>,
        seen: &mut Vec<CardType>,
    ) -> bool {
        for r in &roles[i] {
            if seen.contains(r) {
                continue;
            }
            seen.push(*r);
            let owner = owners.iter().find(|(t, _)| t == r).map(|(_, o)| *o);
            if owner.is_none_or(|o| augment(o, roles, owners, seen)) {
                owners.retain(|(t, _)| t != r);
                owners.push((*r, i));
                return true;
            }
        }
        false
    }
    let mut owners = Vec::new();
    for i in 0..roles.len() {
        if !augment(i, &roles, &mut owners, &mut Vec::new()) {
            return false;
        }
    }
    owners.len() >= cards.len()
}

/// Reveals the top five cards of your library, lets you choose up to one card for each card type among noncreature
/// spells you cast this turn, puts the chosen cards into your hand, and puts the rest on the bottom in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = game.player(you).library.iter().take(5).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    let zcc = game.obj(cx.source_id()).zcc;
    let shown: Vec<(ObjId, Zone)> = cards.iter().map(|c| (*c, Zone::Library)).collect();
    game.revealed.push(crate::state::Revealed { source: cx.source_id(), zcc, paren: false, cards: shown });
    let mut allowed: Vec<CardType> = Vec::new();
    for s in game.watch.spells.iter().filter(|s| s.caster == you && !s.creature) {
        for t in &game.obj(s.card).def.types {
            if !allowed.contains(t) {
                allowed.push(*t);
            }
        }
    }
    let mut chosen: Vec<ObjId> = Vec::new();
    if !allowed.is_empty() {
        loop {
            let possible: Vec<ObjId> = cards
                .iter()
                .copied()
                .filter(|c| {
                    !chosen.contains(c) && {
                        let mut with = chosen.clone();
                        with.push(*c);
                        can_assign(game, &with, &allowed)
                    }
                })
                .collect();
            match ask(game, d, you, &Query::Cards { objs: possible.clone(), required: false }) {
                Answer::Obj(o) if chosen.contains(&o) => chosen.retain(|c| *c != o),
                Answer::Obj(o) if possible.contains(&o) => {
                    chosen.push(o);
                    let more = cards.iter().any(|c| {
                        !chosen.contains(c) && {
                            let mut with = chosen.clone();
                            with.push(*c);
                            can_assign(game, &with, &allowed)
                        }
                    });
                    if !more {
                        break;
                    }
                }
                Answer::Obj(_) => {}
                Answer::Stop => return None,
                _ => break,
            }
            if d.stopped() {
                return None;
            }
        }
    }
    for c in chosen {
        if game.obj(c).zone == Zone::Library {
            game.move_to(c, Zone::Hand);
        }
    }
    let rest: Vec<ObjId> = cards.into_iter().filter(|c| game.obj(*c).zone == Zone::Library).collect();
    if !put_cards(game, d, you, &rest, crate::card::PutCards::BottomRandom) {
        return None;
    }
    Some(())
}
