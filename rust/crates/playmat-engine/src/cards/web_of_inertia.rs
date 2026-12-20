//! Web of Inertia: "At the beginning of combat on each opponent's turn, that player may exile a card from their
//! graveyard. If the player doesn't, creatures they control can't attack you this turn."

use super::*;
use crate::state::ResolvedStatic;

const CANT_ATTACK: &str = "WebOfInertia.WebOfInertiaRestrictionEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("WebOfInertia.WebOfInertiaEffect", apply),
    Handler::restriction(CANT_ATTACK, cant_attack_applies, &[Restrict::CantAttack(always_true)]),
];

/// Offers the active opponent the choice to exile a card from their graveyard; if they cannot or decline, creatures
/// they control cannot attack you this turn (duel approximation matching `CantAttackYouAllEffect`).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0).or(game.active) else {
        return Some(());
    };
    let you = cx.controller();
    let src = cx.source_id();
    let gy = game.player(opp).graveyard.clone();
    if !gy.is_empty() && choose_use(game, d, opp, "Exile a card from your graveyard?")? {
        let chosen = choose_cards(game, d, opp, &gy, &gy, 1, 1, &item_rule(game, cx.item))?;
        if let Some(&card) = chosen.first() {
            game.move_to(card, Zone::Exile);
            if log::kept(game) {
                log::inform(game, format!("{} pays the cost to prevent the effect", log::player(opp)));
            }
        }
    } else {
        let effect: EffectDef =
            serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": CANT_ATTACK})).ok()?;
        let timestamp = game.timestamp();
        game.card_statics.push(ResolvedStatic {
            effect,
            source: src,
            controller: you,
            timestamp,
            targets: vec![(Target::Player(opp), 0)],
            until_turn_of: None,
            lasting: false,
        });
    }
    Some(())
}

/// Applies to creatures controlled by the targeted opponent for the rest of the turn.
fn cant_attack_applies(game: &Game, cx: &StaticCx, attacker: ObjId) -> bool {
    cx.target_player(0) == Some(game.obj(attacker).controller) && game.has_type(attacker, CardType::Creature)
}

fn always_true(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}
