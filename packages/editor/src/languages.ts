/** The song languages of #LANGUAGE: English names in the file, codes for the engine. The engine's tests read this list. */
const NAMES = `af Afrikaans|sq Albanian|am Amharic|ar Arabic|hy Armenian|az Azerbaijani|ba Bashkir|eu Basque|be Belarusian
|bn Bengali|bs Bosnian|br Breton|bg Bulgarian|ca Catalan|zh Chinese|hr Croatian|cs Czech|da Danish|nl Dutch|en English
|et Estonian|fo Faroese|fi Finnish|fr French|gl Galician|ka Georgian|de German|el Greek|gu Gujarati|ht Haitian Creole
|ha Hausa|haw Hawaiian|he Hebrew|hi Hindi|hu Hungarian|is Icelandic|id Indonesian|it Italian|ja Japanese|jw Javanese
|kn Kannada|kk Kazakh|km Khmer|ko Korean|lo Lao|la Latin|lv Latvian|ln Lingala|lt Lithuanian|lb Luxembourgish
|mk Macedonian|mg Malagasy|ms Malay|ml Malayalam|mt Maltese|mi Maori|mr Marathi|mn Mongolian|my Myanmar|ne Nepali
|no Norwegian|nn Nynorsk|oc Occitan|ps Pashto|fa Persian|pl Polish|pt Portuguese|pa Punjabi|ro Romanian|ru Russian
|sa Sanskrit|sr Serbian|sn Shona|sd Sindhi|si Sinhala|sk Slovak|sl Slovenian|so Somali|es Spanish|su Sundanese|sw Swahili
|sv Swedish|tl Tagalog|tg Tajik|ta Tamil|tt Tatar|te Telugu|th Thai|bo Tibetan|tr Turkish|tk Turkmen|uk Ukrainian|ur Urdu
|uz Uzbek|vi Vietnamese|cy Welsh|yi Yiddish|yo Yoruba`.split('|').map(entry => {
  const [code = '', ...name] = entry.trim().split(' ');
  return { code, name: name.join(' ') };
});

/** The codes of "English, Italian" (or "en"), two at most; unknown names are left out. */
export function languageCodes(header: string): string[] {
  const codes = header.split(',').flatMap(part => {
    const word = part.trim().toLowerCase();
    return NAMES.find(({ code, name }) => name.toLowerCase() === word || code === word)?.code ?? [];
  });
  return [...new Set(codes)].slice(0, 2);
}

/** What #LANGUAGE says for a code: its English name. */
export const languageHeader = (code: string): string => NAMES.find(language => language.code === code)?.name ?? '';

/** The interface's language first, then English, then the others. */
export const languageRank = (code: string, locale: string): number => (code === locale.split('-')[0] ? 0 : code === 'en' ? 1 : 2);

/** All of them by their names in the interface's language, the likely ones first. */
export function languageChoices(locale: string): { code: string; name: string }[] {
  const names = new Intl.DisplayNames([locale, 'en'], { type: 'language' });
  return NAMES.map(({ code }) => ({ code, name: names.of(code) ?? code })).sort((a, b) => languageRank(a.code, locale) - languageRank(b.code, locale) || a.name.localeCompare(b.name, locale));
}
