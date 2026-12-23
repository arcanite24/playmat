//! Discordant Spirit: "At the beginning of each end step, if it's an opponent's turn, put a +1/+1 counter on this
//! creature for each 1 damage dealt to you this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value(
    "DiscordantSpirit.DiscordantSpiritValue",
    damage_dealt_to_you,
)];

fn damage_dealt_to_you(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.watch
        .damage
        .iter()
        .filter(|d| d.to == Target::Player(you))
        .map(|d| d.amount)
        .sum()
}
