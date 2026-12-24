//! Haunting Apparition: "Haunting Apparition's power is equal to 1 plus the number of green creature cards in the
//! chosen player's graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value(
    "HauntingApparition.OnePlusGreenCreatureCardsInChosenOpponentsGraveyardCount",
    power_value,
)];

const MARK: &str = "chosen_player:";

fn power_value(game: &Game, _you: Seat, source: ObjId, _x: i32) -> i32 {
    let chosen = game.obj(source).chosen_player.or_else(|| {
        game.obj(source)
            .marks
            .iter()
            .find_map(|m| m.strip_prefix(MARK)?.parse::<Seat>().ok())
    });
    let Some(player) = chosen else {
        return 1;
    };
    let green_creatures = game
        .player(player)
        .graveyard
        .iter()
        .filter(|&&c| game.has_type(c, CardType::Creature) && game.colors(c).contains(&Color::G))
        .count() as i32;
    1 + green_creatures
}
