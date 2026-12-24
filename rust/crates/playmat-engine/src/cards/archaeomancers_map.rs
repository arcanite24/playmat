//! Archaeomancer's Map: "Whenever a land enters under an opponent's control, if that player controls more lands
//! than you, you may put a land card from your hand onto the battlefield."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::condition("ArchaeomancersMap.ArchaeomancersMapCondition", opp_controls_more_lands)];

fn opp_controls_more_lands(game: &Game, you: Seat, _source: ObjId) -> bool {
    let entering = game.resolving_item.as_ref().and_then(|item| item.entering).or_else(|| match game.trigger_cause {
        Some(TriggerCause::Entered(id)) => Some(id),
        _ => None,
    });
    let Some(entering) = entering else { return false };
    let opp = game.obj(entering).controller;
    if opp == you {
        return false;
    }
    let opp_lands =
        game.battlefield.iter().filter(|&&o| game.obj(o).controller == opp && game.has_type(o, CardType::Land)).count();
    let your_lands =
        game.battlefield.iter().filter(|&&o| game.obj(o).controller == you && game.has_type(o, CardType::Land)).count();
    opp_lands > your_lands
}
