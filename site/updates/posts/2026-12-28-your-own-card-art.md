---
title: Your Own Card Art
date: 2026-12-28
tag: Feature Update
version: Dec 2026
summary: Upload your own picture for any card, and everyone at the table sees it on your cards. Works on servers with accounts.
hero: images/2026-12-card-art/upload.jpg
hero_alt: The upload dialog in the deck builder, with a player's picture previewed on Narnam Renegade
hero_fit: contain
---

You can now use your own pictures for your cards. In the deck builder, open **More** on a card and choose **Use your own art…**, then pick a picture or drop one on the card.

- **Just the artwork:** Playmat draws the card's name, cost, type, and power and toughness over it.
- **A finished card:** a picture with its own frame and text is shown as it is.

The picture is cut to a card's shape before it is sent, and a slider picks which part to keep. It then shows on every copy of that card you play, in every deck.

## At the table

![A game seen by the other player: their opponent's Forest shows uploaded art, their own keeps its printed picture](images/2026-12-card-art/table.jpg "Your opponents see your art on your cards. Their own cards don't change.")

Zooming in on a card always shows its rules text, and holding Alt shows the printed card. If you'd rather not see other players' pictures, set **Card styles** in Settings to your own only, or off.

## For people who run a server

Uploads need accounts (`XMAGE_AUTH=true`) and are on by default there. Staff can look through the pictures and take them down under **Card art** in the admin console, and turn uploads off in **Settings**. The [admin guide](../docs/admin.html#card-art) has the limits, and what to change if you use your own reverse proxy config.
