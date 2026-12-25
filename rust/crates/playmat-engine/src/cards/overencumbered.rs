//! Overencumbered: "Enchant opponent. When Overencumbered enters, enchanted opponent creates a Clue token, a Food
//! token, and a Junk token. At the beginning of combat on enchanted opponent's turn, that player may pay {1} for each
//! artifact they control. If they don't, creatures can't attack this combat."

use super::*;
use crate::card::{Amount, ManaCost};
use crate::state::ResolvedStatic;

const CANT_ATTACK: &str = "Overencumbered.CantAttackThisCombat";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("Overencumbered.OverencumberedTokenEffect", apply).tokens(&[
        "ClueArtifactToken",
        "FoodToken",
        "JunkToken",
    ]),
    Handler::effect("Overencumbered.OverencumberedEffect", apply_tax),
    Handler::restriction(
        "Overencumbered.CantAttackThisCombat",
        cant_attack_applies,
        &[Restrict::CantAttack(always_true)],
    ),
];

/// The enchanted opponent creates a Clue token, a Food token, and a Junk token.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let o = game.obj(src);
    let Some(opp) = (if o.zone == Zone::Battlefield { o.attached_to_player } else { o.lki_attached_to_player }) else {
        return Some(());
    };
    for token in cx.tokens {
        let e = EffectDef::CreateTokenEffect {
            token: token.clone(),
            amount: Amount::Fixed(1),
            tapped_and_attacking: false,
            tapped: false,
            attacking: false,
            sacrifice_at_end_of_combat: false,
            sacrifice_at_next_end_step: false,
            haste_until_end_of_turn: false,
            also: None,
            additional_tokens: Vec::new(),
            attach_source: None,
        };
        cx.run_as(game, d, &[e], opp);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}

/// Enchanted opponent may pay {1} for each artifact they control; if they don't, creatures can't attack this combat.
fn apply_tax(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let o = game.obj(src);
    let attached = if o.zone == Zone::Battlefield { o.attached_to_player } else { o.lki_attached_to_player };
    let Some(opp) = cx.player(0).or(attached) else {
        return Some(());
    };
    let amount = game
        .battlefield
        .iter()
        .filter(|&&p| !game.obj(p).phased_out && game.obj(p).controller == opp && game.has_type(p, CardType::Artifact))
        .count() as u32;
    let paid = if amount == 0 {
        true
    } else {
        let cost = ManaCost { generic: amount, text: format!("{{{amount}}}"), ..ManaCost::default() };
        let paid = pay_mana(game, d, opp, &cost);
        if d.stopped() {
            return None;
        }
        paid
    };
    if !paid {
        let attack_effect: EffectDef =
            serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": CANT_ATTACK})).ok()?;
        let ts = game.timestamp();
        game.card_statics.push(ResolvedStatic {
            effect: attack_effect,
            source: cx.source_id(),
            controller: cx.controller(),
            timestamp: ts,
            targets: Vec::new(),
            until_turn_of: None,
            lasting: false,
        });
    }
    Some(())
}

fn cant_attack_applies(game: &Game, _cx: &StaticCx, id: ObjId) -> bool {
    game.has_type(id, CardType::Creature)
        && matches!(
            game.step,
            Some(
                Step::BeginCombat
                    | Step::DeclareAttackers
                    | Step::DeclareBlockers
                    | Step::FirstCombatDamage
                    | Step::CombatDamage
                    | Step::EndCombat
            )
        )
}

fn always_true(_: &Game, _: &StaticCx, _: ObjId) -> bool {
    true
}
