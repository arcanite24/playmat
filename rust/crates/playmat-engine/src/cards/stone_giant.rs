//! Stone Giant: "{T}: Target creature you control with toughness less than Stone Giant's power gains flying until
//! end of turn. Destroy that creature at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::target(
    "StoneGiant.StoneGiantTarget",
    r#"new TargetPermanent(new FilterControlledCreaturePermanent("creature you control with toughness less than {this}'s power"))"#,
    toughness_less_than_source_power,
)];

fn toughness_less_than_source_power(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else { return false };
    game.power_toughness(id).1 < game.power_toughness(src).0
}
