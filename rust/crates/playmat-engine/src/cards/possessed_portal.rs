//! Possessed Portal:
//! - "If a player would draw a card, that player skips that draw instead."
//! - "At the beginning of each end step, each player sacrifices a permanent unless they discard a card."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::replacement(
        "PossessedPortal.PossessedPortalReplacementEffect",
        &[EventType::DrawCard],
        skip_applies,
        skip_replace,
    ),
    Handler::effect("PossessedPortal.PossessedPortalEffect", end_step_effect),
];

fn skip_applies(_game: &Game, _cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::DrawCard
}

fn skip_replace(_game: &mut Game, _cx: &StaticCx, _ev: &mut Event) -> bool {
    true
}

fn end_step_effect(game: &mut Game, d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let mut to_sacrifice = Vec::new();
    for seat in 0..game.seats() {
        if game.player(seat).lost {
            continue;
        }
        let hand = game.player(seat).hand.clone();
        let discarded = if hand.is_empty() {
            Vec::new()
        } else {
            choose_cards(
                game,
                d,
                seat,
                &hand,
                &hand,
                0,
                1,
                "Choose a card to discard or sacrifice a permanent",
            )?
        };
        if let Some(&card) = discarded.first() {
            game.move_to(card, Zone::Graveyard);
            continue;
        }
        let perms: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| game.obj(id).controller == seat)
            .collect();
        if perms.is_empty() {
            continue;
        }
        let chosen = choose_cards(game, d, seat, &perms, &perms, 1, 1, "permanent to sacrifice")?;
        if let Some(&perm) = chosen.first() {
            to_sacrifice.push(perm);
        }
    }
    for perm in to_sacrifice {
        if game.obj(perm).zone == Zone::Battlefield {
            sacrifice(game, perm);
        }
    }
    Some(())
}
