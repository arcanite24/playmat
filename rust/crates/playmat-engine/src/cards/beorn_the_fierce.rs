//! Beorn the Fierce: "Trample. Other Bears you control get +2/+2. At the beginning of combat on your turn, put a
//! trample counter on up to one target creature you control. It becomes a Bear in addition to its other types. Then
//! if you control three or more Bears, draw two cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BeornTheFierce.AddCardSubTypeTargetEffect", apply)
    .args(&["one_of:SubType.BEAR", "one_of:Duration.WhileOnBattlefield"])];

/// `AddCardSubTypeTargetEffect(SubType.BEAR, Duration.WhileOnBattlefield)`: the target becomes a Bear in addition to
/// its other types for as long as it remains on the battlefield.
fn apply(game: &mut Game, _: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(o) = cx.obj(0) else { return Some(()) };
    if game.obj(o).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(o).zcc;
    game.subtypes_while_there.push((o, zcc, "Bear".into()));
    Some(())
}
