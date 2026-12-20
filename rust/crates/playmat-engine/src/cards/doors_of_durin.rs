//! Doors of Durin: "Whenever you attack, scry 2, then you may reveal the top card of your library. If a creature card
//! is revealed this way, put it onto the battlefield tapped and attacking. Until your next turn, it gains trample if
//! you control a Dwarf and hexproof if you control an Elf."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DoorsOfDurin.DoorsOfDurinEffect", apply)];

/// Scry 2, optionally reveal the top card, and if it is a creature card put it onto the battlefield tapped and
/// attacking (granting trample if you control a Dwarf and hexproof if you control an Elf until your next turn).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let rule = item_rule(game, cx.item);
    if !scry(game, d, you, 2, &rule) {
        return None;
    }
    let Some(&card) = game.player(you).library.first() else { return Some(()) };
    let msg = format!("Reveal {} [{}]?", game.obj(card).name(), card.0);
    if !choose_use(game, d, you, &msg)? {
        return Some(());
    }
    let zcc = game.obj(cx.source_id()).zcc;
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc,
        paren: false,
        cards: vec![(card, Zone::Library)],
    });
    if !game.obj(card).def.is(CardType::Creature) {
        return Some(());
    }
    enter_battlefield(game, d, card, you, false);
    if d.stopped() {
        return None;
    }
    if game.obj(card).zone != Zone::Battlefield {
        return Some(());
    }
    game.obj_mut(card).tapped = true;
    let in_combat = matches!(
        game.step,
        Some(Step::DeclareAttackers | Step::DeclareBlockers | Step::FirstCombatDamage | Step::CombatDamage)
    );
    if in_combat {
        let defender = game.opponent(you);
        game.obj_mut(card).attacking = Some(defender);
        join_combat(game, card);
    }
    let has_dwarf =
        game.battlefield.iter().any(|&p| game.obj(p).controller == you && game.has_subtype(p, "Dwarf"));
    let has_elf =
        game.battlefield.iter().any(|&p| game.obj(p).controller == you && game.has_subtype(p, "Elf"));
    let card_zcc = game.obj(card).zcc;
    if has_dwarf {
        Arc::make_mut(&mut game.grants).push(crate::state::Grant {
            target: card,
            zcc: card_zcc,
            ability: AbilityDef::TrampleAbility,
            until_end_of_turn: false,
            until_turn_of: Some(you),
        });
    }
    if has_elf {
        Arc::make_mut(&mut game.grants).push(crate::state::Grant {
            target: card,
            zcc: card_zcc,
            ability: AbilityDef::HexproofAbility,
            until_end_of_turn: false,
            until_turn_of: Some(you),
        });
    }
    Some(())
}
