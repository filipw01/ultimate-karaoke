// The library's search rules (Core SongSearch) for the phone page: accents, punctuation and
// word order do not matter; with few songs found, a typo per word from 4 letters (two from 8) is forgiven too. The
// scope limits it to the artist or the title. The songs that fit best come first (Core Hit); fixtures/song-search.json
// tests both. Songs are the catalog's arrays (/api/library): s[1] title, s[2] artist.
var SongSearch = (function () {
  var SPELLED = { 'ß': 'ss', 'æ': 'ae', 'œ': 'oe', 'ø': 'o', 'ł': 'l', 'đ': 'd', 'ð': 'd', 'þ': 'th', 'ı': 'i', '&': ' and ', "'": '', '’': '', '`': '', '´': '' };
  function fold(text) {
    var out = '';
    var plain = String(text).normalize('NFD').replace(/[̀-ͯ]/g, '').toLowerCase();
    for (var i = 0; i < plain.length; i++) {
      var c = plain[i];
      if (SPELLED[c] !== undefined) out += SPELLED[c];
      else out += /[\p{L}\p{N}]/u.test(c) ? c : ' ';
    }
    return out;
  }
  function words(folded) { return folded.split(' ').filter(function (w) { return w; }); }
  function compact(folded) { return folded.replace(/[^\p{L}\p{N}]/gu, ''); }
  function allowedTypos(n) { return n >= 8 ? 2 : n >= 4 ? 1 : 0; }
  // Typing distance: a wrong, missing or extra letter, or two swapped ones, is one step.
  function distance(a, b, max) {
    if (Math.abs(a.length - b.length) > max) return max + 1;
    var before = [], prev = [], cur = [];
    for (var j = 0; j <= b.length; j++) prev[j] = j;
    for (var i = 1; i <= a.length; i++) {
      cur = [i]; var rowMin = i;
      for (j = 1; j <= b.length; j++) {
        var d = Math.min(prev[j] + 1, cur[j - 1] + 1, prev[j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1));
        if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) d = Math.min(d, before[j - 2] + 1);
        cur[j] = d; rowMin = Math.min(rowMin, d);
      }
      if (rowMin > max) return max + 1;
      before = prev; prev = cur;
    }
    return prev[b.length];
  }
  // The typed word against a word of the song — or its beginning, while it is still being typed.
  function close(typed, word) {
    var k = allowedTypos(typed.length);
    return k > 0 && (distance(typed, word, k) <= k || (word.length > typed.length && distance(typed, word.slice(0, typed.length), k) <= k));
  }

  // Where a song has the typed words, the best first: they are the title or the artist; it starts with them, as whole
  // words or not; the same further on; each word for itself, all whole or not; one only inside a word; with a typo.
  var WHOLE = 0, START = 1, START_OF_LONGER_WORD = 2, WORD = 3, WORD_START = 4, EACH_WORD = 5, EACH_WORD_START = 6, MIDDLE = 7, SIMILAR = 8;
  // The best place where the text begins a word of the title or the artist; undefined: nowhere.
  function place(field, text) {
    var best;
    field.starts.forEach(function (start) {
      if (!field.key.startsWith(text, start)) return;
      var end = start + text.length, isWhole = end === field.key.length || field.starts.indexOf(end) >= 0;
      var hit = start ? (isWhole ? WORD : WORD_START) : end === field.key.length ? WHOLE : isWhole ? START : START_OF_LONGER_WORD;
      if (best === undefined || hit < best) best = hit;
    });
    return best;
  }
  function judge(s, tokens, scope) {
    var title = s.search.title, artist = s.search.artist, phrase = tokens.join('');
    var fields = scope === 'title' ? [title] : scope === 'artist' ? [artist] : [title, artist];
    function best(text) {
      return fields.reduce(function (before, field) {
        var hit = place(field, text);
        return before === undefined || hit < before ? hit : before;
      }, undefined);
    }
    if (fields.length > 1 && (phrase === title.key + artist.key || phrase === artist.key + title.key)) return WHOLE;
    var together = best(phrase);
    if (together !== undefined) return together;
    return Math.max.apply(null, tokens.map(function (t) {
      var hit = best(t);
      return hit === undefined ? MIDDLE : hit === START_OF_LONGER_WORD || hit === WORD_START ? EACH_WORD_START : EACH_WORD;
    }));
  }

  // Once per catalog: each song's title and artist folded — letters and digits only (key), the words, and where in the
  // key each of them starts.
  function prepared(folded) {
    var starts = [], end = 0, all = words(folded);
    all.forEach(function (w) { starts.push(end); end += compact(w).length; });
    return { key: compact(folded), words: all, starts: starts };
  }
  function index(songs) {
    songs.forEach(function (s) {
      var t = prepared(fold(s[1])), a = prepared(fold(s[2]));
      s.search = { title: t, artist: a, all: { key: t.key + a.key, words: t.words.concat(a.words) } };
    });
  }

  // The songs with every typed word in the scope's field ('all': title or artist, 'artist', 'title'); fewer than
  // 10 found → those that match with a typo follow (SongQuery.SimilarBelow). The best hits first; songs of the same hit
  // stay in the order they came in.
  function find(songs, query, scope) {
    var tokens = words(fold(query)).map(compact).filter(function (t) { return t; });
    if (!tokens.length) return songs;
    function field(s) { return s.search[scope] || s.search.all; }
    function plain(s) { var f = field(s); return tokens.every(function (t) { return f.key.indexOf(t) >= 0; }); }
    var byHit = [], count = 0;
    function add(s, hit) { (byHit[hit] = byHit[hit] || []).push(s); }
    var others = songs.filter(function (s) {
      if (!plain(s)) return true;
      add(s, judge(s, tokens, scope));
      count++;
      return false;
    });
    if (count < 10) others.forEach(function (s) {
      var f = field(s);
      if (tokens.every(function (t) { return f.key.indexOf(t) >= 0 || f.words.some(function (w) { return close(t, w); }); })) add(s, SIMILAR);
    });
    // Without the holes: a hit no song has
    return byHit.reduce(function (all, some) { return all.concat(some); }, []);
  }

  // Where a found song has the typed words: all of them in its 'title', all in its 'artist', or 'other': some here, some there.
  // Where they begin words goes before where they are inside one.
  function where(s, query) {
    var tokens = words(fold(query)).map(compact).filter(function (t) { return t; });
    function has(field) { return tokens.every(function (t) { return field.key.indexOf(t) >= 0; }); }
    function similar(field) {
      return tokens.every(function (t) { return field.key.indexOf(t) >= 0 || field.words.some(function (w) { return close(t, w); }); });
    }
    var title = s.search.title, artist = s.search.artist;
    function begins(field) { return tokens.every(function (t) { return place(field, t) !== undefined; }); }
    return begins(title) ? 'title' : begins(artist) ? 'artist' : has(title) ? 'title' : has(artist) ? 'artist' : similar(title) ? 'title' : similar(artist) ? 'artist' : 'other';
  }

  return { index: index, find: find, where: where };
})();
