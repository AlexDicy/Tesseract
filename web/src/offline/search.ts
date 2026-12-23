import type { Note } from "@/api/types"
import { pathOf } from "@/places/tree"

import fillerWords from "../../../crates/core/src/filler_words.txt?raw"
import type { Copy } from "./copy"

const FILLER_WORDS = new Set(fillerWords.split(/\s+/))
/** Compared to the best result. */
const MIN_SCORE = 0.5

interface Options {
  limit: number
  /** Whether the names of places count as well. */
  withPlaces?: boolean
}

/**
 * Compares words, because the model that understands meanings is too large for a phone. Rare words
 * count more, and words may be incomplete or have typos.
 */
export function searchWords(
  { places }: Copy,
  notes: Note[],
  question: string,
  { limit, withPlaces }: Options,
): Note[] {
  const notesByWord = new Map<string, Set<Note>>()
  for (const note of notes) {
    const names = withPlaces
      ? note.stock.flatMap(({ place_id }) =>
          pathOf(places[note.workspace_id] ?? [], place_id).map(({ name }) => name),
        )
      : []
    for (const word of wordsOf([note.text, note.context, ...names].join(" "))) {
      const same = notesByWord.get(word)
      if (same) same.add(note)
      else notesByWord.set(word, new Set([note]))
    }
  }

  const scores = new Map<Note, number>()
  for (const asked of keyWordsOf(question)) {
    const matches = new Map<Note, number>()
    for (const [word, found] of notesByWord) {
      const similarity = compare(asked, word)
      if (similarity === 0) continue
      for (const note of found) matches.set(note, Math.max(similarity, matches.get(note) ?? 0))
    }
    const rarity = Math.log(1 + notes.length / (1 + matches.size))
    for (const [note, similarity] of matches)
      scores.set(note, (scores.get(note) ?? 0) + similarity * rarity)
  }

  const best = Math.max(...scores.values())
  return [...scores]
    .filter(([, score]) => score >= best * MIN_SCORE)
    .sort(([a, scoreA], [b, scoreB]) => scoreB - scoreA || (a.id < b.id ? 1 : -1))
    .slice(0, limit)
    .map(([note]) => note)
}

const wordsOf = (text: string) =>
  new Set(
    text
      .normalize("NFKD")
      .replaceAll(/\p{M}/gu, "")
      .toLowerCase()
      .match(/[\p{L}\p{N}]+/gu),
  )

function keyWordsOf(question: string) {
  const words = wordsOf(question)
  const keyWords = words.difference(FILLER_WORDS)
  return keyWords.size > 0 ? keyWords : words
}

/** From 0 for different words to 1 for the same. */
function compare(asked: string, word: string): number {
  if (asked === word) return 1
  if (asked.length >= 3 && word.startsWith(asked)) return 0.8
  if (asked.length >= 4 && word.includes(asked)) return 0.6
  // Numbers with one other digit mean something else.
  if (/\d/.test(asked)) return 0
  const maxTypos = asked.length >= 8 ? 2 : asked.length >= 4 ? 1 : 0
  return maxTypos > 0 && hasFewTypos(asked, word, maxTypos) ? 0.6 : 0
}

/** The edit distance, in which two swapped letters count as one typo. */
function hasFewTypos(a: string, b: string, max: number): boolean {
  if (Math.abs(a.length - b.length) > max) return false
  let beforeLast: number[] = []
  let last = Array.from({ length: b.length + 1 }, (_, j) => j)
  for (let i = 1; i <= a.length; i++) {
    const row = [i]
    for (let j = 1; j <= b.length; j++) {
      const isSwapped = a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]
      row.push(
        Math.min(
          last[j]! + 1,
          row[j - 1]! + 1,
          last[j - 1]! + (a[i - 1] === b[j - 1] ? 0 : 1),
          isSwapped ? beforeLast[j - 2]! + 1 : Infinity,
        ),
      )
    }
    if (Math.min(...row) > max) return false
    beforeLast = last
    last = row
  }
  return last[b.length]! <= max
}
