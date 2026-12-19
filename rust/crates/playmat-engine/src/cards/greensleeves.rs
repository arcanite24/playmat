//! Greensleeves: "+2: Create a Giant Badger token. -3: Mill three cards. Put all permanent cards from among them into
//! your hand. -8: Until end of turn, creatures you control have base power and toughness 8/8 and gain trample.
//! Greensleeves can be your commander."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Greensleeves.GreensleevesMillEffect", apply)];

/// Mills three cards and puts all permanent cards among the milled cards into your hand.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let top: Vec<ObjId> = game.player(you).library.iter().take(3).copied().collect();
    note(game, EventKind::Milled, Some(you), None, None, top.len() as i32);
    for c in &top {
        game.move_to(*c, Zone::Graveyard);
    }
    for c in top {
        if game.obj(c).zone == Zone::Graveyard && game.obj(c).def.is_permanent_card() {
            game.move_to(c, Zone::Hand);
        }
    }
    Some(())
}
