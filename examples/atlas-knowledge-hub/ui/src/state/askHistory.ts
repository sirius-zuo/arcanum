import type { TurnMeta } from '../components/TurnCard'
import type { AskState } from './ask'

export interface SavedAnswer {
  id: string
  meta: TurnMeta
  state: AskState
}

// Keep new answers available during navigation if session storage is blocked or full.
const unsaved = new Map<string, SavedAnswer>()

function prefix(collection: string) {
  return `atlas.ask.history.${encodeURIComponent(collection)}/`
}

export function saveAnswer(collection: string, answer: SavedAnswer) {
  const key = prefix(collection) + answer.id
  try {
    sessionStorage.setItem(key, JSON.stringify(answer))
    unsaved.delete(key)
  } catch {
    unsaved.set(key, answer)
  }
}

export function readAnswer(collection: string, id: string): SavedAnswer | null {
  const key = prefix(collection) + id
  const fallback = unsaved.get(key)
  if (fallback) return fallback
  try {
    const raw = sessionStorage.getItem(key)
    if (!raw) return null
    const answer = JSON.parse(raw)
    return answer?.id === id && answer.meta && answer.state ? answer : null
  } catch {
    return null
  }
}

export function listAnswers(collection: string) {
  const start = prefix(collection)
  const keys = new Set(unsaved.keys())
  try {
    for (const key of Object.keys(sessionStorage)) keys.add(key)
  } catch {
    // This tab can still read the in-memory entries.
  }
  // IDs begin with the submission timestamp, so newest questions come first.
  return [...keys].filter((key) => key.startsWith(start)).sort().reverse()
    .flatMap((key) => {
      const answer = readAnswer(collection, key.slice(start.length))
      return answer ? [{ id: answer.id, question: answer.meta.question }] : []
    })
}
