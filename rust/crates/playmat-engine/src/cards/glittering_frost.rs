//! Glittering Frost:
//! `AddCardSuperTypeAttachedEffect(SuperType, Duration.WhileOnBattlefield, AttachmentType.AURA)`:
//! "Enchanted land is snow." (Also used by In Bolas's Clutches and On Serra's Wings for `SuperType.LEGENDARY`.)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "AddCardSuperTypeAttachedEffect",
    attached,
    Layer::SuperType(supertype),
)
.args(&["text", "while_on_battlefield", "one_of:AttachmentType.AURA"])];

fn attached(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.attached(cx.source) == Some(id)
}

fn supertype(_: &Game, cx: &StaticCx, _: ObjId) -> Vec<String> {
    cx.args
        .first()
        .and_then(|s| s.trim().strip_prefix("SuperType."))
        .map(|s| vec![s.to_string()])
        .unwrap_or_default()
}
