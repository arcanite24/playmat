//! Nightshade Seer: "{2}{B}, {T}: Reveal any number of black cards in your hand. Target creature gets -X/-X until end
//! of turn, where X is the number of cards revealed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NightshadeSeer.NightshadeSeerEffect", apply)];

/// Has the controller reveal any number of black cards in hand (without a separate yes/no prompt), then gives the
/// targeted creature -X/-X until end of turn where X is the number of cards revealed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let black_in_hand: Vec<ObjId> =
        game.player(you).hand.iter().copied().filter(|&c| game.colors(c).contains(&Color::B)).collect();
    let revealed = choose_cards_rounds(game, d, you, &black_in_hand, 0, usize::MAX)?;
    if !revealed.is_empty() && log::kept(game) {
        let names = revealed.iter().map(|&c| log::object(game, c)).collect::<Vec<_>>().join(", ");
        log::inform(game, format!("{} reveals {}", log::player(you), names));
    }
    let x = -(revealed.len() as i32);
    if let Some(target) = cx.obj(0) {
        if game.obj(target).zone == Zone::Battlefield && x != 0 {
            boost(game, target, x, x, Duration::EndOfTurn);
        }
    }
    Some(())
}
