//! Silver Wyvern: "{U}: Change the target of target spell or ability that targets only Silver Wyvern. The new
//! target must be a creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("SilverWyvern.SilverWyvernPredicate", check)];

fn check(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else { return false };
    let Some(item) = game.stack.iter().find(|s| s.card == id) else { return false };
    let mut found_any = false;
    for t in item.targets.iter().flatten() {
        match *t {
            Target::Obj(o) if o == src => found_any = true,
            _ => return false,
        }
    }
    found_any
}
