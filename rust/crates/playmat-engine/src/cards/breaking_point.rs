//! Breaking Point: "Any player may have Breaking Point deal 6 damage to them. If no one does, destroy all creatures.
//! Creatures destroyed this way can't be regenerated."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BreakingPoint.BreakingPointDestroyEffect", apply)];

/// Asks each player in turn order starting with the controller if they want Breaking Point to deal 6 damage to them.
/// If nobody chooses to take the damage, destroys all creatures (they can't be regenerated).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let src = cx.source_id();
    let seats = game.seats();
    let spell_name = game.obj(src).def.name.clone();
    let spell_log = log::object(game, src);
    let mut destroy_creatures = true;

    for offset in 0..seats {
        let player = (controller + offset) % seats;
        if game.player(player).lost {
            continue;
        }
        let message = format!("Have {spell_log} deal 6 damage to you?");
        if choose_use(game, d, player, &message)? {
            destroy_creatures = false;
            deal_damage(game, src, Target::Player(player), 6, false);
            if log::kept(game) {
                log::inform(game, format!("{} has {spell_name} deal 6 to them", log::player(player)));
            }
        }
    }

    if destroy_creatures {
        for p in game.battlefield.iter().copied().collect::<Vec<_>>() {
            if game.has_type(p, CardType::Creature) {
                destroy_with(game, p, false);
            }
        }
    }
    Some(())
}
