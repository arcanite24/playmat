//! Hunted by The Family: "Choose up to four target creatures you don't control. For each of them, that creature's
//! controller faces a villainous choice: That creature becomes a 1/1 white Human creature and loses all abilities, or
//! you create a token that's a copy of it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HuntedByTheFamily.HuntedByTheFamilyEffect", apply)];

/// For each targeted creature, its controller chooses between turning it into a 1/1 white Human with no abilities
/// (losing other card types) or letting the spell's controller create a token copy of it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    for target_id in cx.objs(0) {
        if game.obj(target_id).zone != Zone::Battlefield {
            continue;
        }
        let player = game.obj(target_id).controller;
        let msg = format!(
            "{} becomes a 1/1 white Human and loses all abilities? (Otherwise, {} creates a token copy of it.)",
            game.obj(target_id).name(),
            log::player(controller)
        );
        if choose_use(game, d, player, &msg)? {
            let old = game.obj(target_id).def.clone();
            let at = game.timestamp();
            let mut def = (*old).clone();
            def.types = vec![crate::card::CardType::Creature];
            def.subtypes = vec!["Human".to_string()];
            def.all_creature_types = false;
            def.colors = vec![crate::card::Color::W];
            def.abilities.clear();
            def.power = 1;
            def.toughness = 1;
            let new_def = Arc::new(def);
            let ob = game.obj_mut(target_id);
            ob.lost_all = ob.lost_all.max(2);
            if ob.printed_def.is_none() {
                ob.printed_def = Some(ob.until_end_of_turn_def.clone().unwrap_or_else(|| old.clone()));
            }
            ob.def = new_def.clone();
            if ob.until_end_of_turn_def.is_some() {
                ob.until_end_of_turn_def = Some(new_def);
            }
            ob.base_pt = Some((1, 1));
            ob.base_pt_at = at;
        } else {
            token_copy(game, d, target_id, controller, None);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
