//! Mairsil, the Pretender: "When Mairsil, the Pretender enters, you may exile an artifact or creature card from your
//! hand or graveyard and put a cage counter on it. Mairsil, the Pretender has all activated abilities of all cards
//! you own in exile with cage counters on them. You may activate each of those abilities only once each turn."

use super::*;
use crate::card::{Amount, Color, Mana, ManaMake};

pub const HANDLERS: &[Handler] = &[
    Handler::effect("MairsilThePretender.MairsilThePretenderExileEffect", apply),
    Handler::continuous(
        "MairsilThePretender.MairsilThePretenderGainAbilitiesEffect",
        is_source,
        Layer::Ability(cage_abilities),
    ),
];

fn is_source(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source && game.obj(id).zone == Zone::Battlefield
}

fn cage_abilities(game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let mut out = Vec::new();
    for &c in game.exile.iter() {
        let co = game.obj(c);
        if co.owner != cx.controller || co.counter("cage") <= 0 {
            continue;
        }
        for ab in &co.def.abilities {
            if let Some(once) = as_once_per_turn(ab) {
                out.push(once);
            }
        }
    }
    out
}

fn as_once_per_turn(ab: &AbilityDef) -> Option<AbilityDef> {
    Some(match ab {
        AbilityDef::SimpleActivatedAbility { effects, cost, targets, rule, may_activate, .. } => {
            AbilityDef::LimitedTimesPerTurnActivatedAbility {
                effects: effects.clone(),
                cost: cost.clone(),
                targets: targets.clone(),
                rule: rule.clone(),
                limit: 1,
                condition: None,
                sorcery: false,
                may_activate: may_activate.clone(),
            }
        }
        AbilityDef::ActivateAsSorceryActivatedAbility { effects, cost, targets, rule, may_activate } => {
            AbilityDef::LimitedTimesPerTurnActivatedAbility {
                effects: effects.clone(),
                cost: cost.clone(),
                targets: targets.clone(),
                rule: rule.clone(),
                limit: 1,
                condition: None,
                sorcery: true,
                may_activate: may_activate.clone(),
            }
        }
        AbilityDef::LimitedTimesPerTurnActivatedAbility {
            effects,
            cost,
            targets,
            rule,
            condition,
            sorcery,
            may_activate,
            ..
        } => AbilityDef::LimitedTimesPerTurnActivatedAbility {
            effects: effects.clone(),
            cost: cost.clone(),
            targets: targets.clone(),
            rule: rule.clone(),
            limit: 1,
            condition: condition.clone(),
            sorcery: *sorcery,
            may_activate: may_activate.clone(),
        },
        AbilityDef::ExhaustAbility { effects, cost, targets, sorcery, rule, condition, .. } => {
            AbilityDef::LimitedTimesPerTurnActivatedAbility {
                effects: effects.clone(),
                cost: cost.clone(),
                targets: targets.clone(),
                rule: rule.clone(),
                limit: 1,
                condition: condition.clone(),
                sorcery: *sorcery,
                may_activate: None,
            }
        }
        AbilityDef::EquipAbility { effects, cost, targets, rule, .. } => {
            AbilityDef::LimitedTimesPerTurnActivatedAbility {
                effects: effects.clone(),
                cost: cost.clone(),
                targets: targets.clone(),
                rule: rule.clone(),
                limit: 1,
                condition: None,
                sorcery: true,
                may_activate: None,
            }
        }
        AbilityDef::LoyaltyAbility { effects, cost, targets, rule } => {
            AbilityDef::LimitedTimesPerTurnActivatedAbility {
                effects: effects.clone(),
                cost: cost.clone(),
                targets: targets.clone(),
                rule: rule.clone(),
                limit: 1,
                condition: None,
                sorcery: true,
                may_activate: None,
            }
        }
        AbilityDef::PowerUpAbility { effects, cost, targets, rule } => {
            AbilityDef::LimitedTimesPerTurnActivatedAbility {
                effects: effects.clone(),
                cost: cost.clone(),
                targets: targets.clone(),
                rule: rule.clone(),
                limit: 1,
                condition: None,
                sorcery: false,
                may_activate: None,
            }
        }
        AbilityDef::ManaAbility { make, cost, no_tap, condition, effects, rule, .. } => AbilityDef::ManaAbility {
            make: make.clone(),
            cost: cost.clone(),
            no_tap: *no_tap,
            condition: condition.clone(),
            per_turn: Some(1),
            effects: effects.clone(),
            rule: rule.clone(),
        },
        AbilityDef::WhiteManaAbility { cost, effects } => fixed_mana(Color::W, 1, cost, false, effects, ""),
        AbilityDef::BlueManaAbility { cost, effects } => fixed_mana(Color::U, 1, cost, false, effects, ""),
        AbilityDef::BlackManaAbility { cost, effects } => fixed_mana(Color::B, 1, cost, false, effects, ""),
        AbilityDef::RedManaAbility { cost, effects } => fixed_mana(Color::R, 1, cost, false, effects, ""),
        AbilityDef::GreenManaAbility { cost, effects } => fixed_mana(Color::G, 1, cost, false, effects, ""),
        AbilityDef::ColoredManaAbility { color, amount, effects, cost, no_tap, rule, .. } => {
            fixed_mana(*color, *amount, cost, *no_tap, effects, rule)
        }
        AbilityDef::ColorlessManaAbility { effects, cost, no_tap, amount, rule, .. } => AbilityDef::ManaAbility {
            make: ManaMake::Fixed { mana: Mana { colorless: *amount, ..Mana::default() } },
            cost: cost.clone(),
            no_tap: *no_tap,
            condition: None,
            per_turn: Some(1),
            effects: effects.clone(),
            rule: rule.clone(),
        },
        AbilityDef::AnyColorManaAbility { amount, effects, cost, no_tap, rule } => AbilityDef::ManaAbility {
            make: ManaMake::AnyOneColor { amount: Amount::Fixed(*amount as i32) },
            cost: cost.clone(),
            no_tap: *no_tap,
            condition: None,
            per_turn: Some(1),
            effects: effects.clone(),
            rule: rule.clone(),
        },
        _ => return None,
    })
}

fn fixed_mana(
    color: Color,
    amount: u32,
    cost: &[crate::card::CostDef],
    no_tap: bool,
    effects: &[EffectDef],
    rule: &str,
) -> AbilityDef {
    AbilityDef::ManaAbility {
        make: ManaMake::Fixed { mana: Mana::of(color, amount) },
        cost: cost.to_vec(),
        no_tap,
        condition: None,
        per_turn: Some(1),
        effects: effects.to_vec(),
        rule: rule.to_string(),
    }
}

/// Lets you exile up to one artifact or creature card from your hand or graveyard and put a cage counter on it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let from_hand = choose_use(game, d, you, "Exile a card from your hand? (No = from graveyard)")?;
    let pool: Vec<ObjId> = if from_hand {
        game.player(you)
            .hand
            .iter()
            .copied()
            .filter(|&c| game.obj(c).is(CardType::Artifact) || game.obj(c).is(CardType::Creature))
            .collect()
    } else {
        game.player(you)
            .graveyard
            .iter()
            .copied()
            .filter(|&c| game.obj(c).is(CardType::Artifact) || game.obj(c).is(CardType::Creature))
            .collect()
    };
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &pool, &pool, 0, 1, &rule)?;
    let Some(&card) = chosen.first() else {
        return Some(());
    };
    let expected = if from_hand { Zone::Hand } else { Zone::Graveyard };
    if game.obj(card).zone != expected {
        return Some(());
    }
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        game.obj_mut(card).add_counters("cage", 1);
    }
    Some(())
}
