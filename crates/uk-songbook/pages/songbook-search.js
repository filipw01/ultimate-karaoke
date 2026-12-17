// The library's search rules (Core SongSearch) for the guest page and the mobile DJ page: accents, punctuation and
// word order do not matter; with few songs found, a typo per word from 4 letters (two from 8) is forgiven too. The
// scope limits it to the artist or the title. Songs are the catalog's arrays (/api/library): s[1] title, s[2] artist.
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

  // Once per catalog: each song's title and artist folded — letters and digits only (key) and the words.
  function index(songs) {
    songs.forEach(function (s) {
      var title = fold(s[1]), artist = fold(s[2]);
      var t = { key: compact(title), words: words(title) }, a = { key: compact(artist), words: words(artist) };
      s.search = { title: t, artist: a, all: { key: t.key + a.key, words: t.words.concat(a.words) } };
    });
  }

  // The songs with every typed word in the scope's field ('all': title or artist, 'artist', 'title'); fewer than
  // 10 found → those that match with a typo follow (SongQuery.SimilarBelow).
  function find(songs, query, scope) {
    var tokens = words(fold(query)).map(compact).filter(function (t) { return t; });
    if (!tokens.length) return songs;
    function field(s) { return s.search[scope] || s.search.all; }
    function plain(s) { var f = field(s); return tokens.every(function (t) { return f.key.indexOf(t) >= 0; }); }
    var found = songs.filter(plain);
    if (found.length >= 10) return found;
    return found.concat(songs.filter(function (s) {
      var f = field(s);
      return !plain(s) && tokens.every(function (t) { return f.key.indexOf(t) >= 0 || f.words.some(function (w) { return close(t, w); }); });
    }));
  }

  return { index: index, find: find };
})();
