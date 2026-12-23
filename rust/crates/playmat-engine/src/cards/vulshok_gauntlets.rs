//! Vulshok Gauntlets: "Equipped creature gets +4/+2 and doesn't untap during its controller's untap step."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("VulshokGauntlets.VulshokGauntletsEffect", Rule::CantUntap(equipped_in_untap))];

fn equipped_in_untap(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.step == Some(Step::Untap) && game.attached(cx.source) == Some(id)
}
