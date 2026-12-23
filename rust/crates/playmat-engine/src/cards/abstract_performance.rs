//! Abstract Performance: "Exile the top four cards of your library in a face-down pile, then exile the top four cards
//! of your library in a face-up pile. An opponent chooses one of those piles. Put that pile into your graveyard. Look
//! at the cards in the other pile. You may cast a spell from among them without paying its mana cost. Put the rest
//! into your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AbstractPerformance.AbstractPerformanceEffect", apply)];

/// Exiles the top four cards face down and the next top four face up, has an opponent pick one pile to put into your
/// graveyard, lets you cast up to one nonland card from the other pile without paying its mana cost, and puts the rest
/// into your hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let opp = if game.seats() <= 2 {
        game.opponent(you)
    } else {
        let rule = item_rule(game, cx.item);
        match choose_target(game, d, you, &TargetDef::TargetOpponent, Some(cx.source_id()), &rule, false)?
            .first()
            .copied()
        {
            Some(Target::Player(p)) => p,
            _ => return Some(()),
        }
    };

    let pile1 = exile_top_four(game, you, false);
    let pile2 = exile_top_four(game, you, true);

    if log::kept(game) && !pile2.is_empty() {
        let cards: Vec<(ObjId, Zone)> = pile2.iter().map(|c| (*c, Zone::Exile)).collect();
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc: cx.source.1,
            paren: false,
            cards,
        });
    }

    let chose_pile1 = choose_use(game, d, opp, "Choose a pile to put into your opponent's graveyard.")?;
    let (grave_pile, rest_pile) = if chose_pile1 { (pile1, pile2) } else { (pile2, pile1) };

    for &c in &grave_pile {
        game.obj_mut(c).face_down = false;
        game.obj_mut(c).exiled_face_down = false;
        if game.obj(c).zone == Zone::Exile {
            game.move_to(c, Zone::Graveyard);
        }
    }

    for &c in &rest_pile {
        game.obj_mut(c).face_down = false;
        game.obj_mut(c).exiled_face_down = false;
    }

    let spells: Vec<ObjId> = rest_pile
        .iter()
        .copied()
        .filter(|&c| game.obj(c).zone == Zone::Exile && !game.has_type(c, CardType::Land))
        .collect();
    if !spells.is_empty() {
        let rule = item_rule(game, cx.item);
        let picked = choose_cards(game, d, you, &spells, &spells, 0, 1, &rule)?;
        if let Some(&card) = picked.first() {
            let cast_eff = EffectDef::MayCastTargetCardEffect { any_mana: false, free: true, then_exile: false };
            cx.run_on(game, d, &[cast_eff], vec![Target::Obj(card)]);
            if d.stopped() {
                return None;
            }
        }
    }

    for c in rest_pile {
        if game.obj(c).zone == Zone::Exile {
            game.move_to(c, Zone::Hand);
        }
    }
    Some(())
}

/// Exiles up to the top four cards of `you`'s library; if `face_up` is false, marks them exiled face down.
fn exile_top_four(game: &mut Game, you: Seat, face_up: bool) -> Vec<ObjId> {
    let top: Vec<ObjId> = game.player(you).library.iter().take(4).copied().collect();
    for &c in &top {
        game.move_to(c, Zone::Exile);
    }
    let exiled: Vec<ObjId> = top.into_iter().filter(|&c| game.obj(c).zone == Zone::Exile).collect();
    if !face_up {
        for &c in &exiled {
            game.obj_mut(c).face_down = true;
            game.obj_mut(c).exiled_face_down = true;
        }
    }
    exiled
}
