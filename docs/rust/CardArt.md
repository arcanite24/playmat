# Card art

Players' own pictures for cards: one per card name and account, which everyone at the table sees on that player's
cards. It is the `CardArt` group (`XMAGE_ROUTE_CARDART`), written for both servers at once: Java's
`mage.server.cardart` and `CardArtApi`, and `rust/crates/playmat-platform/src/card_art.rs`.

## What Rust answers

All of it, on the bridge's own `db/card_art.db`, so either side reads what the other wrote:

- `cardArtUpload`, `cardArtRemove`: the signed-in account's picture for a card.
- `cardArtOf`: the pictures of up to 16 players, for a match and for one's own cards.
- `adminCardArt`, `adminCardArtRemove`: staff's list and removal (moderator role), with the audit entry.
- `GET /card-art/<id>`: the picture. The gateway answers it whatever the route says; Java answers it on 17174.

`serverInfo.cardArt` says whether the server takes uploads: it has accounts, and staff haven't turned the `cardArt`
setting off. The setting is stored under Java's name (`runtime.cardArt`), and both servers read it afresh.

A change runs in one `BEGIN IMMEDIATE` transaction; in `shadow` it is rolled back. The upload's time differs between
the two servers in `shadow`, so its comparison always reports one; use `java` or
`rust` for this group.

## The rules both keep

- A still WebP or JPEG, told by its bytes: at most 512 KB, 100 to 1600 pixels a side. 200 cards per account.
- A picture's id is the SHA-256 of its bytes. Equal pictures are kept once, and go with their last user.
- Nothing decodes the picture on the server. Only its header is read, and browsers get it with `nosniff`.

The tests are the same cases on both sides: `CardArtTest` and the tests in `card_art.rs`.
