//! Painter's Servant: "As Painter's Servant enters the battlefield, choose a color. All cards that aren't on the
//! battlefield, spells, and permanents are the chosen color in addition to their other colors."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::continuous("PaintersServant.PaintersServantEffect", affects_all, Layer::Color(add_chosen_color))];

fn affects_all(game: &Game, cx: &StaticCx, _id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield && super::hall_of_triumph::chosen_color(game, cx.source).is_some()
}

fn add_chosen_color(game: &Game, cx: &StaticCx, _id: ObjId) -> Option<(Vec<Color>, bool)> {
    let color = super::hall_of_triumph::chosen_color(game, cx.source)?;
    Some((vec![color], false))
}
