//! Lim-Dul the Necromancer: "Whenever a creature an opponent controls dies, you may pay {1}{B}. If you do, return that
//! card to the battlefield under your control. If it's a creature, it's a Zombie in addition to its other creature
//! types."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LimDulTheNecromancer.LimDulTheNecromancerEffect", apply)];

/// Returns the targeted card from the graveyard to the battlefield under the controller's control, adding the Zombie
/// subtype if it is a creature.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = cx.objs(0).into_iter().filter(|c| game.obj(*c).zone == Zone::Graveyard).collect();
    if cards.is_empty() {
        return Some(());
    }
    for c in cards {
        enter_battlefield(game, d, c, you, false);
        if game.obj(c).zone == Zone::Battlefield && game.has_type(c, CardType::Creature) {
            let zcc = game.obj(c).zcc;
            game.subtypes_while_there.push((c, zcc, "Zombie".into()));
        }
    }
    Some(())
}
