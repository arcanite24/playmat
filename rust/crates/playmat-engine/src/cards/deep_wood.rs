//! Deep Wood: "Cast this spell only during the declare attackers step and only if you've been attacked this step.
//! Prevent all damage that would be dealt to you this turn by attacking creatures."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "DeepWood.DeepWoodEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)];

/// Preventable damage dealt to the controller by an attacking creature (live or LKI on the battlefield).
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !cx.preventable(ev, false) || ev.kind != EventType::DamagePlayer || ev.player != cx.controller || ev.amount <= 0
    {
        return false;
    }
    let Some(src) = ev.source else { return false };
    is_attacking_creature(game, src)
}

fn is_attacking_creature(game: &Game, id: ObjId) -> bool {
    let o = game.obj(id);
    if o.zone == Zone::Battlefield {
        (o.attacking.is_some() || o.attacking_pw.is_some()) && game.has_type(id, CardType::Creature)
    } else if game.lookback.contains(&id) {
        let was_attacking = game.combat_groups.iter().any(|g| g.attacker == id && g.left.is_some());
        let was_creature = o.lki_def.as_ref().unwrap_or(&o.def).is(CardType::Creature);
        was_attacking && was_creature
    } else {
        false
    }
}

/// Prevents all of that damage.
fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, i32::MAX);
    false
}
