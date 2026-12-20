//! Coordinated Barrage: "Choose a creature type. Coordinated Barrage deals damage to target attacking or blocking
//! creature equal to the number of permanents you control of the chosen type."

use super::gain_all_creature_types_attached_effect::CREATURE_TYPES;
use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CoordinatedBarrage.CoordinatedBarrageEffect", apply)];

/// Asks the controller to choose a creature type, counts permanents they control of that subtype, and deals that much
/// damage to the target attacking or blocking creature.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let choices: Vec<String> = CREATURE_TYPES.iter().map(|s| s.to_string()).collect();
    let q = Query::Choice { message: "Choose a creature type".into(), choices };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) if CREATURE_TYPES.contains(&t.as_str()) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let damage = game
        .battlefield
        .iter()
        .filter(|p| game.obj(**p).controller == you && game.has_subtype(**p, &chosen))
        .count() as i32;
    if let Some(target) = cx.obj(0) {
        if game.obj(target).zone == Zone::Battlefield {
            deal_damage(game, cx.source_id(), Target::Obj(target), damage, false);
        }
    }
    Some(())
}
