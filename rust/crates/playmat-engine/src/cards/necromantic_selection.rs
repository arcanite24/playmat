//! Necromantic Selection: "Destroy all creatures, then return a creature card put into a graveyard this way to the
//! battlefield under your control. It's a black Zombie in addition to its other colors and types. Exile Necromantic
//! Selection."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NecromanticSelection.NecromanticSelectionEffect", apply)];

/// Destroys all active creatures, then lets the controller return a creature card put into a graveyard this way to
/// the battlefield under their control as a black Zombie in addition to its other colors and types.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| !game.obj(o).phased_out && game.has_type(o, CardType::Creature))
        .collect();
    let mut put_in_gy = Vec::new();
    for p in creatures {
        let is_token = game.obj(p).token;
        destroy(game, p);
        if !is_token && game.obj(p).zone == Zone::Graveyard && game.has_type(p, CardType::Creature) {
            put_in_gy.push(p);
        }
    }
    if put_in_gy.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &put_in_gy, &put_in_gy, 1, 1, &item_rule(game, cx.item))?;
    if let Some(&card) = chosen.first() {
        if game.obj(card).zone == Zone::Graveyard {
            put_onto_battlefield(game, d, card, you);
            if d.stopped() {
                return None;
            }
            if game.obj(card).zone == Zone::Battlefield {
                let zcc = game.obj(card).zcc;
                game.subtypes_while_there.push((card, zcc, "Zombie".into()));
                if !game.obj(card).def.colors.contains(&Color::B) {
                    let old = game.obj(card).def.clone();
                    let mut def = (*old).clone();
                    def.colors.push(Color::B);
                    def.colors.sort();
                    let ob = game.obj_mut(card);
                    if ob.printed_def.is_none() {
                        ob.printed_def = Some(ob.until_end_of_turn_def.clone().unwrap_or(old));
                    }
                    ob.def = Arc::new(def);
                }
            }
        }
    }
    Some(())
}
