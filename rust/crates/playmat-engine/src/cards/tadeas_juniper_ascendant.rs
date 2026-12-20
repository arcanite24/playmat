//! Tadeas, Juniper Ascendant: "Whenever a creature you control with reach attacks, untap it and it can't be blocked
//! by creatures with greater power this combat."

use super::*;
use crate::state::ResolvedStatic;

const EVASION: &str = "TadeasJuniperAscendant.TadeasJuniperAscendantEvasionEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TadeasJuniperAscendant.TadeasJuniperAscendantEffect", apply),
    Handler::restriction(EVASION, evasion_applies, &[Restrict::CantBeBlocked(blocker_has_greater_power)]),
];

/// Untaps the attacking creature and registers a combat-scoped evasion restriction preventing creatures with greater
/// power from blocking it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    untap_permanent(game, perm);
    let perm_zcc = game.obj(perm).zcc;
    let effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": EVASION})).ok()?;
    let ts = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: cx.source_id(),
        controller: cx.controller(),
        timestamp: ts,
        targets: vec![(Target::Obj(perm), perm_zcc)],
        until_turn_of: None,
        lasting: false,
    });
    Some(())
}

fn evasion_applies(game: &Game, cx: &StaticCx, attacker: ObjId) -> bool {
    if !matches!(
        game.step,
        Some(
            Step::BeginCombat
                | Step::DeclareAttackers
                | Step::DeclareBlockers
                | Step::FirstCombatDamage
                | Step::CombatDamage
                | Step::EndCombat
        )
    ) {
        return false;
    }
    matches!(cx.targets.first(), Some(&(Target::Obj(o), zcc)) if o == attacker && game.obj(attacker).zcc == zcc)
}

fn blocker_has_greater_power(game: &Game, _cx: &StaticCx, attacker: ObjId, blocker: ObjId) -> bool {
    game.power_toughness(blocker).0 > game.power_toughness(attacker).0
}
