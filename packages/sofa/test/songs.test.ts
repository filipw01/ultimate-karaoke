import { assignments } from '../src/library/singers.ts';
import type { Entry } from '../src/library/host.ts';
import type { Translate } from '../src/texts.ts';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { sortedBy, columns } from '../src/library/host.ts';
import { NO_FILTERS, decadeLabel, filtersOn, sourceIdsOf } from '../src/library/filters.ts';
import { moved, rowOfSlot, scrollToShow } from '../src/library/window.ts';
import { swapped, toggled, withVoice } from '../src/library/singers.ts';

test('title and all fifteen settings columns; plays and ratings best first, a second click turns it round', () => {
  assert.equal(columns.length,16);
  const q = { ...NO_FILTERS, sortBy:'Title', searchIn:'All', descending:false } as const;
  assert.equal(sortedBy(q,'Title').descending,true);
  for (const best of ['Plays','Ratings','Liked','Accuracy'] as const) {
    assert.equal(sortedBy(q,best).descending,true);
    assert.equal(sortedBy({ ...q, ...sortedBy(q,best) },best).descending,false);
  }
  assert.equal(sortedBy(q,'Year').descending,false);
});
test('all folders excludes remote sources', () => {
  const local = {id:'usb',label:'USB',path:'/usb',available:true,enabled:true};
  assert.deepEqual(sourceIdsOf('local',[local,{...local,id:'usdb',path:null}]),['usb']);
});
test('the last row stays reachable in a recycled table', () => {
  assert.equal(moved(0,Infinity,420),419);
  assert.equal(rowOfSlot(19,410,20),419);
  assert.equal(scrollToShow(419,0,500,40),420*43-460);
});
test('everyone, swapping duet voices and keeping the last singer', () => {
  assert.deepEqual(toggled([1],[1,2],2),[]);
  const v={voice1:[1],voice2:[]};
  assert.deepEqual(withVoice(v,1,undefined),v);
  assert.deepEqual(swapped(v),{voice1:[],voice2:[1]});
});

test('duet parts keep descriptions and fill in each missing name independently', () => {
  const t: Translate = (_, n) => 'Głos '+n;
  const player = () => 'Anna';
  const entry: Entry = { id:1, song:{id:'x',title:'',artist:'',isDuet:true,voiceNames:['Freddie Mercury',' ']},
    singers:[{playerId:1,voice:-1}] };
  assert.deepEqual(assignments(entry,player,t),['Anna: Freddie Mercury / Głos 2']);
  entry.named = [{who:{name:'Ola'},voice:1}];
  assert.deepEqual(assignments(entry,player,t),['Ola: Głos 2']);
  entry.song.isDuet = false;
  assert.deepEqual(assignments(entry,player,t),['Ola']);
});

test('every filter that is on says what it is and turns itself off alone', () => {
  const t: Translate = (key, ...args) => [key, ...args].join(' ');
  assert.deepEqual([1890, 1900, 1950, 1990, 2000, 2020].map(decade => decadeLabel(decade, t)),
    ['songs.decade 1890', 'songs.decade 1900', 'songs.decade_1900s 50', 'songs.decade_1900s 90', 'songs.decade 2000', 'songs.decade 2020']);
  const q = { ...NO_FILTERS, sortBy:'Title', searchIn:'All', descending:false } as const;
  const usb = {id:'usb',label:'USB',path:'/usb',available:true,enabled:true};
  const on = (query: Parameters<typeof filtersOn>[0]) => filtersOn(query, [usb], t).map(one => one.label);
  assert.deepEqual(on({ ...q, search:'love' }), []);
  const all = { ...q, search:'love', rating:'Stars2', language:'Polish', genre:'Pop', decade:1980, tag:'draft', sourceIds:['usb'] } as const;
  assert.deepEqual(on(all as never), ['★★','Polish','Pop','songs.decade_1900s 80','library.filter_drafts','USB']);
  for (const [i, { off }] of filtersOn(all as never, [usb], t).entries()) assert.equal(on({ ...all, ...off } as never).length, 5, String(i));
  assert.deepEqual(on({ ...q, rating:'Duets', sourceIds:['usb','more'] }), ['library.filter_duets','library.filter_local_folders']);
});
