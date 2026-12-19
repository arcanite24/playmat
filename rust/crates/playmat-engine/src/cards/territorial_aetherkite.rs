//! Territorial Aetherkite: "When this creature enters, you get {E}{E}. Then you may pay one or more {E}. When you do,
//! this creature deals that much damage to each other creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TerritorialAetherkite.TerritorialAetherkiteEffect", apply)];

/// Gives you two energy, lets you pay any amount of energy, and deals that much damage from this creature to each
/// other creature.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let src = cx.source_id();
    add_energy(game, you, 2);
    let total = energy(game, you);
    let pay = if total <= 0 {
        0
    } else {
        let q = Query::Amount { min: 0, max: total };
        loop {
            match ask(game, d, you, &q) {
                Answer::Int(n) if (0..=total).contains(&n) => break n,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        }
    };
    if pay <= 0 || energy(game, you) < pay {
        return Some(());
    }
    add_energy(game, you, -pay);
    let others: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| id != src && game.has_type(id, CardType::Creature))
        .collect();
    for creature in others {
        if game.obj(creature).zone == Zone::Battlefield {
            deal_damage(game, src, Target::Obj(creature), pay, false);
        }
    }
    Some(())
}
