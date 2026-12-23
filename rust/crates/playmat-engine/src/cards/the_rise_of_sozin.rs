//! The Rise of Sozin // Fire Lord Sozin:
//! - Chapter II: "Choose a card name. Search target opponent's graveyard, hand, and library for up to four cards with
//!   that name and exile them. Then that player shuffles."
//! - Fire Lord Sozin: "Whenever Fire Lord Sozin deals combat damage to a player, you may pay {X}. When you do, put
//!   any number of target creature cards with total mana value X or less from that player's graveyard onto the
//!   battlefield under your control."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TheRiseOfSozin.TheRiseOfSozinEffect", exile_by_name),
    Handler::effect("TheRiseOfSozin.FireLordSozinEffect", fire_lord_sozin),
];

fn exile_by_name(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let Some(chosen_name) =
        game.names_chosen.iter().rev().find(|(s, _)| *s == src).map(|(_, n)| n.clone())
    else {
        return Some(());
    };
    let mut matching: Vec<ObjId> = Vec::new();
    for &c in &game.player(opp).graveyard {
        if game.obj(c).name() == chosen_name {
            matching.push(c);
        }
    }
    for &c in &game.player(opp).hand {
        if game.obj(c).name() == chosen_name {
            matching.push(c);
        }
    }
    if !cards::cant_search_library(game, you, opp, src) {
        for &c in &game.player(opp).library {
            if game.obj(c).name() == chosen_name {
                matching.push(c);
            }
        }
    }
    let to_exile = if matching.len() <= 4 {
        matching
    } else {
        choose_cards(game, d, you, &matching, &matching, 0, 4, &format!("up to four cards named {chosen_name}"))?
    };
    for c in to_exile {
        game.move_to(c, Zone::Exile);
    }
    let mut library = game.player(opp).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(opp).library = library;
    Some(())
}

fn fire_lord_sozin(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let Some(damaged_player) = cx
        .player(0)
        .or_else(|| game.combat_damaged_players.iter().rev().find(|&&(s, _)| s == src).map(|&(_, p)| p))
    else {
        return Some(());
    };
    if !choose_use(game, d, you, "Pay {X}?")? {
        return Some(());
    }
    let x = loop {
        match ask(game, d, you, &Query::Amount { min: 0, max: i32::MAX }) {
            Answer::Int(n) if n >= 0 => break n,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let cost = ManaCost { generic: x as u32, ..ManaCost::default() };
    if !pay_mana(game, d, you, &cost) {
        if d.stopped() {
            return None;
        }
        return Some(());
    }
    let mut remaining = x.max(0) as u32;
    let mut chosen: Vec<ObjId> = Vec::new();
    loop {
        let eligible: Vec<ObjId> = game
            .player(damaged_player)
            .graveyard
            .iter()
            .copied()
            .filter(|&c| {
                !chosen.contains(&c)
                    && game.has_type(c, CardType::Creature)
                    && game.obj(c).def.mana_value() <= remaining
            })
            .collect();
        if eligible.is_empty() {
            break;
        }
        let picked = choose_cards(
            game,
            d,
            you,
            &eligible,
            &eligible,
            0,
            1,
            &format!("creature cards with total mana value {remaining} or less"),
        )?;
        let Some(&card) = picked.first() else {
            break;
        };
        let mv = game.obj(card).def.mana_value();
        remaining = remaining.saturating_sub(mv);
        chosen.push(card);
    }
    for c in chosen {
        if game.obj(c).zone == Zone::Graveyard {
            enter_battlefield(game, d, c, you, false);
        }
    }
    Some(())
}
