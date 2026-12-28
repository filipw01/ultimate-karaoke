// ── The page opens. ──
(async () => {
  const ahead = songsAhead;
  // The secure page first learns who it is (phone.js)
  if (location.protocol === 'https:') { await loadPhone(); await entering; }
  await Promise.all([loadTexts(), refresh()]);
  // The state may have come before the words.
  show();
  // Without a name the list is there too, only not shown yet. Refused for the PIN: told once it is in.
  ahead.then(answer => { if (!answer) tellOpening('nowhere'); else if (answer.ok) tellOpening(songsCameFrom()); });

  // On the page where a name is asked for there are no songs to wait for.
  ahead.then(loadFonts);

  every(3000, refresh);
  every(2000, () => isJoined() && Promise.all([
    library && refreshControls(),
    ['homeView', 'makeView'].includes(tab) && checkJob(),
    ['homeView', 'sungView', 'queueView'].includes(tab) && refreshTonight(),
  ]));
  // Back from another app: at once, not with the next turn.
  document.addEventListener('visibilitychange', () => {
    if (document.hidden || !state) return;
    refresh();
    if (isJoined() && library) refreshControls();
  });
})();
