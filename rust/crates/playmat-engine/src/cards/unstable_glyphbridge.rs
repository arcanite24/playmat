//! Unstable Glyphbridge // Sandswirl Wanderglyph:
//! Front: "When Unstable Glyphbridge enters, if you cast it, for each player, choose a creature with power 2 or less
//! that player controls. Then destroy all creatures except creatures chosen this way."
//! Back: "Whenever an opponent casts a spell during their turn, they can't attack you or planeswalkers you control
//! this turn. Each opponent who attacked you or a planeswalker you control this turn can't cast spells."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("UnstableGlyphbridge.UnstableGlyphbridgeEffect", glyphbridge_effect),
    Handler::rule(
        "UnstableGlyphbridge.SandswirlWanderglyphCantCastEffect",
        Rule::CantCast(sandswirl_cant_cast),
    ),
    Handler::restriction(
        "UnstableGlyphbridge.CantAttackSourcePlayerOrPlaneswalkerThisTurnEffect",
        cant_attack_applies,
        &[Restrict::CantAttack(always_cant_attack)],
    ),
];

/// For each player in turn order starting with the controller, the controller chooses a creature with power 2 or less
/// that player controls (if any). Then destroy all other creatures on the battlefield.
fn glyphbridge_effect(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut kept = Vec::new();
    for k in 0..game.seats() {
        let p = (you + k) % game.seats();
        if game.player(p).lost {
            continue;
        }
        let candidates: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|o| {
                !game.obj(*o).phased_out
                    && game.obj(*o).controller == p
                    && game.has_type(*o, CardType::Creature)
                    && game.power_toughness(*o).0 <= 2
            })
            .collect();
        if candidates.is_empty() {
            continue;
        }
        if let Some(&o) = choose_cards(game, d, you, &candidates, &candidates, 1, 1, "creature")?.first() {
            kept.push(o);
        }
    }
    let to_destroy: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|o| !game.obj(*o).phased_out && game.has_type(*o, CardType::Creature) && !kept.contains(o))
        .collect();
    for o in to_destroy {
        destroy(game, o);
    }
    Some(())
}

/// Active opponent who attacked the controller this turn cannot cast spells.
/// Note: `game.watch.attacked_players` records attacks on players directly; attacks solely against planeswalkers
/// are not yet recorded in `TurnWatch` after combat ends.
fn sandswirl_cant_cast(game: &Game, cx: &StaticCx, seat: Seat, _id: ObjId, _face: &CardDef) -> bool {
    game.active == Some(seat)
        && cx.opponent(seat)
        && game.watch.attacked_players.iter().any(|(_, _, defender)| *defender == cx.controller)
}

/// Resolved `CantAttackSourcePlayerOrPlaneswalkerThisTurnEffect`: in a duel, every player or planeswalker an
/// opponent's creature can attack is the controller or a planeswalker they control.
fn cant_attack_applies(game: &Game, cx: &StaticCx, attacker: ObjId) -> bool {
    cx.target_player(0) == Some(game.obj(attacker).controller)
}

fn always_cant_attack(_: &Game, _: &StaticCx, _: ObjId) -> bool {
    true
}
