//! Skirk Drill Sergeant: "Whenever Skirk Drill Sergeant or another Goblin dies, you may pay {2}{R}. If you do, reveal
//! the top card of your library. If it's a Goblin permanent card, put it onto the battlefield. Otherwise, put it into
//! your graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SkirkDrillSergeant.SkirkDrillSergeantEffect", apply)];

fn is_permanent_card(game: &Game, id: ObjId) -> bool {
    [
        CardType::Artifact,
        CardType::Battle,
        CardType::Creature,
        CardType::Enchantment,
        CardType::Land,
        CardType::Planeswalker,
    ]
    .iter()
    .any(|t| game.has_type(id, *t))
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(&top) = game.player(you).library.first() else { return Some(()) };
    log::inform(game, format!("{} reveals {}", log::player(you), log::object(game, top)));
    if game.has_subtype(top, "Goblin") && is_permanent_card(game, top) {
        put_onto_battlefield(game, d, top, you);
    } else {
        game.move_to(top, Zone::Graveyard);
    }
    Some(())
}
