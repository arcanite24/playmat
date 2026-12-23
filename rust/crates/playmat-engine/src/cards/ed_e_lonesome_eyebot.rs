//! ED-E, Lonesome Eyebot: "Flying. ED-E My Love -- Whenever you attack, if the number of attacking creatures is
//! greater than the number of quest counters on ED-E, Lonesome Eyebot, put a quest counter on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition(
    "EDELonesomeEyebot.EDELonesomeEyebotCondition",
    attackers_gt_quest_counters,
)];

fn attackers_gt_quest_counters(game: &Game, _you: Seat, src: ObjId) -> bool {
    if game.obj(src).zone != Zone::Battlefield {
        return false;
    }
    let attackers = game
        .battlefield
        .iter()
        .filter(|&&id| game.obj(id).attacking.is_some() && game.has_type(id, CardType::Creature))
        .count() as i32;
    attackers > game.obj(src).counter("quest")
}
