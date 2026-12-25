//! Malik, Grim Manipulator: "When Malik, Grim Manipulator enters, you and target opponent each secretly choose a
//! creature that player controls. Then those choices are revealed, and that player sacrifices those creatures."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MalikGrimManipulator.NeganTheColdBloodedEffect", apply)];

/// Controller and target opponent each choose a creature the opponent controls; the choices are logged and those
/// creatures are sacrificed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let pool: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| !game.obj(o).phased_out && game.obj(o).controller == opp && game.has_type(o, CardType::Creature))
        .collect();
    if pool.is_empty() {
        return Some(());
    }
    let msg = format!("creature controlled by {}", log::player(opp));
    let opp_msg = format!("destroy creature controlled by {}", log::player(opp));
    let you_choice = choose_cards(game, d, you, &pool, &pool, 1, 1, &msg)?.first().copied();
    let opp_choice = choose_cards(game, d, opp, &pool, &pool, 1, 1, &opp_msg)?.first().copied();
    let mut choices: Vec<ObjId> = Vec::new();
    if let Some(id) = you_choice {
        choices.push(id);
    }
    if let Some(id) = opp_choice {
        if !choices.contains(&id) {
            choices.push(id);
        }
    }
    for creature in choices {
        if game.obj(creature).zone != Zone::Battlefield {
            continue;
        }
        if log::kept(game) {
            let name = log::object(game, creature);
            if you_choice == Some(creature) {
                log::inform(game, format!("{} chose {}", log::player(you), name));
            }
            if opp_choice == Some(creature) {
                log::inform(game, format!("{} chose {}", log::player(opp), name));
            }
        }
        sacrifice(game, creature);
    }
    Some(())
}
