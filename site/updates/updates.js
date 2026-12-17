// Progressive enhancement for /updates/: category filter pills.
(function () {
  var buttons = document.querySelectorAll('.upd-filter');
  var cards = document.querySelectorAll('.upd-card[data-tag]');
  if (!buttons.length || !cards.length) return;

  buttons.forEach(function (btn) {
    btn.addEventListener('click', function () {
      var tag = btn.getAttribute('data-tag') || 'all';
      buttons.forEach(function (b) {
        b.setAttribute('aria-pressed', b === btn ? 'true' : 'false');
      });
      cards.forEach(function (card) {
        var match = tag === 'all' || card.getAttribute('data-tag') === tag;
        card.hidden = !match;
      });
    });
  });
})();
