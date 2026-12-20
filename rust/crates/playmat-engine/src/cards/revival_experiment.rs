//! Revival Experiment: "For each permanent type, return up to one card of that type from your graveyard to the
//! battlefield. You lose 3 life for each card returned this way. Exile Revival Experiment."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RevivalExperiment.RevivalExperimentEffect", apply)];

const PERMANENT_TYPES: [CardType; 6] = [
    CardType::Artifact,
    CardType::Battle,
    CardType::Creature,
    CardType::Enchantment,
    CardType::Land,
    CardType::Planeswalker,
];

/// Checks whether each card in `cards` can be assigned a distinct permanent card type (`CardTypeAssignment`).
fn can_assign(game: &Game, cards: &[ObjId]) -> bool {
    let roles: Vec<Vec<CardType>> = cards
        .iter()
        .map(|c| game.obj(*c).def.types.iter().copied().filter(|t| PERMANENT_TYPES.contains(t)).collect())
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

/// Lets the controller choose up to one permanent card per permanent type from their graveyard, returns them to the
/// battlefield together, and causes the controller to lose 3 life for each card that entered the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let graveyard: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|c| game.obj(*c).def.is_permanent_card())
        .collect();
    let mut chosen: Vec<ObjId> = Vec::new();
    loop {
        let possible: Vec<ObjId> = graveyard
            .iter()
            .copied()
            .filter(|c| {
                !chosen.contains(c) && {
                    let mut with = chosen.clone();
                    with.push(*c);
                    can_assign(game, &with)
                }
            })
            .collect();
        match ask(game, d, you, &Query::Cards { objs: possible.clone(), required: false }) {
            Answer::Obj(o) if chosen.contains(&o) => chosen.retain(|c| *c != o),
            Answer::Obj(o) if possible.contains(&o) => {
                chosen.push(o);
                let more = graveyard.iter().any(|c| {
                    !chosen.contains(c) && {
                        let mut with = chosen.clone();
                        with.push(*c);
                        can_assign(game, &with)
                    }
                });
                if !more {
                    break;
                }
            }
            Answer::Obj(_) | Answer::Player(_) | Answer::Unknown => {}
            Answer::Stop => return None,
            _ => break,
        }
        if d.stopped() {
            return None;
        }
    }
    if !put_cards(game, d, you, &chosen, crate::card::PutCards::Battlefield) {
        return None;
    }
    let returned = chosen.iter().filter(|c| game.obj(**c).zone == Zone::Battlefield).count() as i32;
    lose_life(game, you, 3 * returned);
    Some(())
}
