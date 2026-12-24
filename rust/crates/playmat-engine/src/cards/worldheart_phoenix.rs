//! Worldheart Phoenix: "Flying. You may cast Worldheart Phoenix from your graveyard by paying {W}{U}{B}{R}{G} rather
//! than paying its mana cost. If you do, it enters with two +1/+1 counters on it."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::as_though(
    "WorldheartPhoenix.WorldheartPhoenixPlayEffect",
    AsThough::PlayThen(play, add_counters),
)
.in_any_zone()];

fn play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _face: &CardDef) -> Option<PlayWay> {
    if id != cx.source || seat != cx.controller || game.obj(id).zone != Zone::Graveyard {
        return None;
    }
    Some(PlayWay {
        mana: ManaCost::parse("{W}{U}{B}{R}{G}").ok(),
        costs: Vec::new(),
    })
}

fn add_counters(game: &mut Game, d: &mut dyn Decider, _source: ObjId, controller: Seat, spell: ObjId) -> Option<()> {
    super::add_counter_entering_creature_effect::add_for_spell(game, d, controller, spell, "+1/+1 2")
}
