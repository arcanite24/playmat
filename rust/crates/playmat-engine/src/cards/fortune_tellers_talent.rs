//! Fortune Teller's Talent: "You may look at the top card of your library any time. Level 2: As long as you've cast
//! a spell this turn, you may play cards from the top of your library. Level 3: Spells you cast from anywhere other
//! than your hand cost {2} less to cast."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("FortuneTellersTalent.FortuneTellersTalentCondition", check)];

fn check(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.watch.spells.iter().any(|s| s.caster == you)
}
