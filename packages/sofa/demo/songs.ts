import { createMemo, createSignal } from 'solid-js';
import { NO_FILTERS } from '../src/library/filters.ts';
import { cell, type Entry, type LibraryQuery, type Mark, type RatingFilter, type SongRow, type SongsHost } from '../src/library/host.ts';

export function fakeSongs(calls: string[], lang = 'en'): SongsHost {
  const sources = [
    { id:'home', label:lang === 'pl' ? 'Dom' : 'Home', path:'/songs', enabled:true, available:true },
    { id:'usb', label:'USB', path:'/usb', enabled:true, available:true },
    { id:'usdb', label:'USDB', path:null, enabled:true, available:true },
  ];
  const rows: SongRow[] = Array.from({length:420}, (_,i) => {
    const sourceId = sources[i%3]!.id;
    const artist = ['Blue Moon','Ola','Złote Lato','Atlas','Night Bus','Fala','Mira','Neon Park','Echo','River City','Luna'][i%11]!;
    return { id:String(i), sourceId, title:['After Midnight','Jeszcze raz','Cherry Sky','Echoes','Daleko','Summer Lights','Two Voices','Last Train','Krople','Satellites','Nad wodą','The Sound','Czerwiec','New Day','Runaway','Tides','Moonrise','Dance','Together','Wróć'][i%20]! + (i>=220 ? ' II' : ''),
      artist, language:i%2 ? 'Polski' : 'English', genre:['Pop','Rock','Disco','Soul'][i%4]!,year:1990+i%35,
      tags:i%17 ? 'Party' : 'Draft', edition:'Vol. '+(1+i%6),creator:'Astra', bpm:280+i%70,
      stars:sourceId === 'usdb' ? i%5 : null, isDuet:i%6===0, isDraft:i%17===0, hasAudio:sourceId !== 'usdb',
      hasVideo:i%4===0,hasYoutube:sourceId === 'usdb',chart:sourceId === 'usdb' ? null : artist+'.txt' };
  });
  const [query,change] = createSignal<LibraryQuery>({...NO_FILTERS,searchIn:'All',sortBy:'Plays',descending:true});
  const [selected,select] = createSignal<string | undefined>('246');
  const [marks,mark] = createSignal<Record<string,Mark>>({});
  const markOf = (id:string) => marks()[id] ?? {favourite:+id%7===0,broken:+id%37===12,blacklisted:+id%53===1,note:''};
  const numbers = {plays:Object.fromEntries(rows.map((s,i)=>[s.id,(i*17)%47])),
    ratings:Object.fromEntries(rows.map((s,i)=>[s.id,{count:3+i%11,liked:4+i%10/10,accuracy:3+i%20/10}]))};
  const ratings: RatingFilter[] = ['Favourites','Duets','Broken','Blacklisted','Stars1','Stars2','Stars3','Stars4'];
  const matches = (s:SongRow,r:RatingFilter) => r==='Duets' ? s.isDuet : r==='Favourites' ? markOf(s.id).favourite :
    r==='Broken' ? markOf(s.id).broken : r==='Blacklisted' ? markOf(s.id).blacklisted : s.stars === Number(r.at(-1));
  const decadeOf = (s:SongRow) => Math.floor(s.year!/10)*10;
  const sorted = () => {
    const q=query();
    const filtered=rows.filter(s => (!q.rating || matches(s,q.rating)) && (!q.language || s.language===q.language) &&
      (!q.tag || s.tags===q.tag) && (!q.genre || s.genre===q.genre) && (!q.decade || decadeOf(s)===q.decade) && (!q.sourceIds || q.sourceIds.includes(s.sourceId)) &&
      (q.searchIn==='Title'?s.title:q.searchIn==='Artist'?s.artist:s.title+' '+s.artist).toLowerCase().includes(q.search.toLowerCase()));
    return filtered.sort((a,b) => (q.descending?-1:1)*String(cell(host,a,q.sortBy)??'').localeCompare(String(cell(host,b,q.sortBy)??''),lang,{numeric:true}));
  };
  const order = () : SongRow[] => ordered();
  const choices = (key:'language'|'genre'|'tags'|'sourceId') => [...new Set(rows.map(s=>s[key]!))].map(value=>({value,count:rows.filter(s=>s[key]===value).length}));
  const total=rows.length;
  const names = (song: SongRow) => song.isDuet ? ['Freddie Mercury','David Bowie'] as const : [null,null] as const;
  const entry = (id:number,song:SongRow,players:number[]):Entry => ({ id,song:{...song,voiceNames:names(song)}, singers:(players.length?players:[1,2]).map((playerId,i)=>({playerId,voice:song.isDuet?i%2:0})) });
  let next=5;
  const [queue,setQueue]=createSignal([entry(1,rows[6]!,[]),entry(2,rows[1]!,[2]),entry(3,rows[7]!,[1]),entry(4,rows[15]!,[])]);
  const [requests,request]=createSignal([{id:"guest-22",song:rows[13]!,guest:{name:'Marta',fromBefore:false}}]);
  const [defaults,setNewSongsFor]=createSignal<number[]>([]);
  const host: SongsHost = {
    query, async changeQuery(q){change({...query(),...q});select(undefined);},select,selectedRow:()=>order().findIndex(s=>s.id===selected()),
    columns:()=>['Artist','Year','Language','Genre','Media','Plays'],sources:()=>sources,scanning:()=>undefined,
    rowCount:()=>order().length,songAt:i=>order()[i],numbers:()=>numbers,failures:()=>new Map(),
    result:createMemo(()=>({total,filters:{ratings:ratings.map(value=>({value,count:rows.filter(s=>matches(s,value)).length})),
      languages:choices('language'),genres:choices('genre'),decades:[1990,2000,2010,2020].map(value=>({value,count:rows.filter(s=>decadeOf(s)===value).length})),decadeTotal:total,tags:choices('tags'),sources:choices('sourceId'),
      ratingTotal:total,languageTotal:total,genreTotal:total,tagTotal:total,sourceTotal:total}})),
    markOf,changeMark:(id,m)=>mark({...marks(),[id]:{...markOf(id),...m}}),
    async songDetails(id){
      const song=rows[+id]!;
      return {song,hasPicture:false,gapMs:300,voice1:names(song)[0],voice2:names(song)[1],
        notes:{singingEndsSec:175,phrases:36,notes:224,goldenShare:.12,rapNotes:2,freestyleNotes:3,lowest:'C3',highest:'A4'},
        files:song.chart?[{kind:'Chart',name:song.chart,exists:true}]:[],problems:[],text:'#TITLE:'+song.title+'\n: 0 2 4 La\nE',
        youtubeId:song.hasYoutube?'demo':null};
    },
    pictureOf:()=>'',showSongInFolder:id=>calls.push('folder '+id),openSongOnUsdb:id=>calls.push('USDB '+id),
    openSongOnYoutube:id=>calls.push('YouTube '+id),edit:s=>calls.push('edit '+s.id),addFolder:()=>calls.push('folder'),
    party:()=>({queue:queue(),requests:requests(),newSongsFor:defaults()}),setNewSongsFor,
    activePlayers:()=>[1,2],playerName:id=>id===1?'Anna':'Ola',
    enqueue:(id,players)=>setQueue([...queue(),entry(next++,rows[+id]!,players)]),
    setWhoSings:(id,who)=>setQueue(queue().map(e=>e.id!==id?e:{...e,singers:(who.players.length?who.players:[1,2]).map(playerId=>({playerId,voice:who.voices?.voice2.includes(playerId)?1:0}))})),
    moveInQueue(id,to){const q=queue().slice();q.splice(to,0,q.splice(q.findIndex(e=>e.id===id),1)[0]!);setQueue(q);},
    removeFromQueue:id=>setQueue(queue().filter(e=>e.id!==id)),clearQueue:()=>setQueue([]),
    acceptRequest(id){const r=requests().find(r=>r.id===id)!;setQueue([...queue(),{...entry(next++,r.song,[]),guest:r.guest}]);host.dismissRequest(id);},
    dismissRequest:id=>request(requests().filter(r=>r.id!==id)),
  };
  const ordered = createMemo(sorted);
  return host;
}
