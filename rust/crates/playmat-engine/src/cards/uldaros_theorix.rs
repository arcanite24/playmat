//! Uldaros Theorix: "Flying. When Uldaros Theorix enters, if you cast him, exile up to one target nonland card of
//! each card type from your graveyard. Copy those cards. You may cast any number of spells with total mana value 6 or
//! less from among the copies without paying their mana costs."

use super::*;

const MAX_TOTAL_MANA_VALUE: u32 = 6;

const NONLAND_TYPES: [CardType; 8] = [
    CardType::Artifact,
    CardType::Battle,
    CardType::Creature,
    CardType::Enchantment,
    CardType::Instant,
    CardType::Kindred,
    CardType::Planeswalker,
    CardType::Sorcery,
];

pub const HANDLERS: &[Handler] = &[
    Handler::effect("UldarosTheorix.UldarosTheorixEffect", apply),
    Handler::condition("UldarosTheorix.UldarosTheorixCondition", cast_him),
    Handler::target(
        "UldarosTheorix.UldarosTheorixTarget",
        "new TargetCardInYourGraveyard(0, Integer.MAX_VALUE, StaticFilters.FILTER_CARD, false)",
        can_target,
    ),
];

/// `CastFromEverywhereSourceCondition` worded as "you cast him".
fn cast_him(game: &Game, _you: Seat, source: ObjId) -> bool {
    let o = game.obj(source);
    o.zone == Zone::Stack || o.cast || (o.zone != Zone::Battlefield && o.cast_lki)
}

/// Checks whether each card in `cards` can be assigned a distinct nonland card type (`CardTypeAssignment`).
fn can_assign(game: &Game, cards: &[ObjId]) -> bool {
    let roles: Vec<Vec<CardType>> = cards
        .iter()
        .map(|c| game.obj(*c).def.types.iter().copied().filter(|t| NONLAND_TYPES.contains(t)).collect())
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

/// Accepts nonland cards that keep the chosen set assignable to distinct nonland card types.
fn can_target(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    if game.obj(id).def.is(CardType::Land) {
        return false;
    }
    let mut cards: Vec<ObjId> = Vec::new();
    for t in &game.chosen_before {
        if let Target::Obj(o) = t {
            if *o != id && !cards.contains(o) {
                cards.push(*o);
            }
        }
    }
    cards.push(id);
    can_assign(game, &cards)
}

/// Exiles the targeted cards from your graveyard, copies them in exile, and lets you cast any number of those copies
/// with total mana value 6 or less without paying their mana costs.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let targets: Vec<ObjId> = cx.objs(0);
    for &c in &targets {
        if game.obj(c).zone == Zone::Graveyard {
            game.move_to(c, Zone::Exile);
        }
    }
    let exiled: Vec<ObjId> = targets.into_iter().filter(|c| game.obj(*c).zone == Zone::Exile).collect();
    if exiled.is_empty() {
        return Some(());
    }
    let mut copies = Vec::new();
    for c in exiled {
        let def = game.obj(c).def.clone();
        let copy = game.create_obj(def, you, Zone::Exile);
        Arc::make_mut(&mut game.exile).push(copy);
        game.obj_mut(copy).token = true;
        copies.push(copy);
    }
    let max = copies.len();
    let mut cast_count = 0usize;
    let mut total_mv = 0u32;
    let castable = |game: &Game, cards: &[ObjId], total_mv: u32| -> Vec<ObjId> {
        cards
            .iter()
            .copied()
            .filter(|c| {
                game.obj(*c).zone == Zone::Exile
                    && !game.obj(*c).is(CardType::Land)
                    && game.obj(*c).def.mana_value() + total_mv <= MAX_TOTAL_MANA_VALUE
            })
            .collect()
    };
    if castable(game, &copies, total_mv).is_empty() {
        return Some(());
    }
    loop {
        let options = castable(game, &copies, total_mv);
        let card = match options.len() {
            0 => None,
            1 => Some(options[0]),
            _ => {
                let rule = item_rule(game, cx.item);
                choose_cards(game, d, you, &options, &options, 0, 1, &rule)?.first().copied()
            }
        };
        let mut cast = false;
        if let Some(card) = card {
            let mv = game.obj(card).def.mana_value();
            let message = format!("Cast spell without paying its mana cost ({})?", log::object(game, card));
            if choose_use(game, d, you, &message)? {
                cast = cast_free(game, d, you, card);
                if d.stopped() {
                    return None;
                }
                if cast {
                    total_mv += mv;
                }
            }
        }
        copies.retain(|c| game.obj(*c).zone != Zone::Stack);
        if copies.is_empty() || castable(game, &copies, total_mv).is_empty() {
            break;
        }
        if cast {
            cast_count += 1;
            if cast_count >= max {
                break;
            }
        } else {
            let message = format!("You can cast {} more spells for free. Continue casting?", max - cast_count);
            if !choose_use(game, d, you, &message)? {
                break;
            }
        }
    }
    Some(())
}
