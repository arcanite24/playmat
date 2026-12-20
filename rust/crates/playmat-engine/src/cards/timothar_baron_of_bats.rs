//! Timothar, Baron of Bats: "Ward--Discard a card. Whenever another nontoken Vampire you control dies, you may pay
//! {1} and exile it. If you do, create a 1/1 black Bat creature token with flying. It gains 'When this creature
//! deals combat damage to a player, sacrifice it and return the exiled card to the battlefield tapped.'"

use super::*;
use crate::card::{ManaCost, PutCards};

const RETURN_HANDLER: &str = "TimotharBaronOfBats.TimotharBaronOfBatsReturnEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TimotharBaronOfBats.TimotharBaronOfBatsCreateBatEffect", apply).tokens(&["BatToken"]),
    Handler::effect("TimotharBaronOfBats.TimotharBaronOfBatsReturnEffect", return_exiled),
];

/// Offers to pay {1} and exile the dying Vampire card; if done, creates a Bat token linked to it and grants the
/// token the combat-damage sacrifice-and-return triggered ability.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(died) = cx.item.died.map(|(o, _)| o).or_else(|| cx.obj(0)) else {
        return Some(());
    };
    if game.obj(died).zone != Zone::Graveyard || game.obj(died).token {
        return Some(());
    }
    let display_name = game.obj(died).name().to_string();
    let prompt = format!(
        "Pay {{1}} and exile {display_name}? If you do, create a create a 1/1 black Bat creature token with flying. It gains \"When this creature deals combat damage to a player, sacrifice it and return the exiled card to the battlefield tapped\"."
    );
    if !choose_use(game, d, you, &prompt)? {
        return Some(());
    }
    let cost = ManaCost { generic: 1, text: "{1}".into(), ..ManaCost::default() };
    if !pay_mana(game, d, you, &cost) {
        return (!d.stopped()).then_some(());
    }
    game.move_to(died, Zone::Exile);
    if game.obj(died).zone != Zone::Exile {
        return Some(());
    }
    let before = game.battlefield.iter().copied().collect::<Vec<_>>();
    cx.create_tokens(game, d, &cx.tokens[0], 1);
    if d.stopped() {
        return None;
    }
    let made: Vec<ObjId> =
        game.battlefield.iter().copied().filter(|o| !before.contains(o) && game.obj(*o).token).collect();
    if made.is_empty() {
        return Some(());
    }
    let Ok(ability) = serde_json::from_value::<AbilityDef>(serde_json::json!({
        "class": "TriggeredAbility",
        "on": {"e": "combat_damage_to_player"},
        "effects": [
            {"class": "SacrificeSourceEffect"},
            {"class": "CardEffect", "handler": RETURN_HANDLER}
        ],
        "optional": false,
        "rule": "When this creature deals combat damage to a player, sacrifice it and return the exiled card to the battlefield tapped."
    })) else {
        return Some(());
    };
    for bat in made {
        let bat_zcc = game.obj(bat).zcc;
        game.obj_mut(died).exiled_with = Some((bat, bat_zcc));
        game.exiled_for_source.push((bat, bat_zcc, died));
        Arc::make_mut(&mut game.grants).push(crate::state::Grant {
            target: bat,
            zcc: bat_zcc,
            ability: ability.clone(),
            until_end_of_turn: false,
            until_turn_of: None,
        });
    }
    Some(())
}

/// Returns the exiled card linked to this Bat token to the battlefield tapped under its owner's control.
fn return_exiled(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let cards: Vec<ObjId> = game
        .exiled_for_source
        .iter()
        .filter_map(|&(s, sz, c)| {
            if s == cx.source.0
                && sz == cx.source.1
                && game.obj(c).zone == Zone::Exile
                && !game.obj(c).token
                && game.obj(c).exiled_with == Some(cx.source)
            {
                Some(c)
            } else {
                None
            }
        })
        .collect();
    if cards.is_empty() {
        return Some(());
    }
    let mut by_owner: Vec<(Seat, Vec<ObjId>)> = Vec::new();
    for c in cards {
        let owner = game.obj(c).owner;
        if let Some((_, list)) = by_owner.iter_mut().find(|(s, _)| *s == owner) {
            if !list.contains(&c) {
                list.push(c);
            }
        } else {
            by_owner.push((owner, vec![c]));
        }
    }
    for (owner, list) in by_owner {
        if !put_cards(game, d, owner, &list, PutCards::BattlefieldTapped) {
            return None;
        }
    }
    Some(())
}
