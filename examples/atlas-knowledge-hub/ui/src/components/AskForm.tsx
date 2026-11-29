import { ArrowUp, ChevronDown, SlidersHorizontal, Square } from 'lucide-react'
import { useEffect, useRef, useState } from 'react'
import type { FormEvent, KeyboardEvent } from 'react'
import { Link } from 'react-router-dom'
import type { Bootstrap, GenerateMode } from '../api/types'
import { ASK_PREFILL_KEY } from '../lib/askPrefill'
import { Card } from './Card'

export interface AskSubmit {
  question: string
  mode: GenerateMode
  /** Only set for a non-default generator. */
  generator: string | undefined
  verify: boolean
}

export const EXAMPLE_QUESTIONS = [
  'Who is the on-call lead for the team that owns the navigation stack?',
  'How much annual leave do I get each year?',
  'Why did 212 robots stop moving at the Northgate warehouse in Utrecht?',
  'How long does the HX-2 battery last and how fast does it charge?',
]

interface AskFormProps {
  boot: Bootstrap
  /** A run is in flight: the submit button becomes Stop. */
  busy: boolean
  onSubmit: (v: AskSubmit) => void
  onStop: () => void
  /** Set when the server refused verification; disables the toggle and explains why. */
  verifyDisabledReason?: string | null
  /** A turn failed: put its question back (when the box is empty) so the user can retry. */
  restore?: { key: number | string; text: string } | null
  focusQuestion?: boolean
  showExamples?: boolean
}

/** Read and remove the question another page left for Ask. Safe when storage is blocked. */
function consumePrefill(): string | null {
  try {
    const v = sessionStorage.getItem(ASK_PREFILL_KEY)
    if (v !== null) sessionStorage.removeItem(ASK_PREFILL_KEY)
    return v
  } catch {
    return null
  }
}

export function AskForm({ boot, busy, onSubmit, onStop, verifyDisabledReason, restore, showExamples = true, focusQuestion = false }: AskFormProps) {
  const defaultGen = boot.generators.find((g) => g.is_default)?.name ?? boot.generators[0]?.name ?? ''
  const [question, setQuestion] = useState('')
  const [mode, setMode] = useState<GenerateMode>('answer')
  const [generator, setGenerator] = useState(defaultGen)
  const [verify, setVerify] = useState(false)

  const input = useRef<HTMLTextAreaElement>(null)
  useEffect(() => {
    if (focusQuestion) input.current?.focus()
  }, [focusQuestion])

  // An effect, not an initializer: it survives StrictMode's double render and consumes once.
  useEffect(() => {
    const v = consumePrefill()
    if (v) setQuestion(v)
  }, [])

  const restoreKey = restore?.key
  const restoreText = restore?.text
  useEffect(() => {
    if (restoreKey !== undefined && restoreText) setQuestion((q) => (q.trim() === '' ? restoreText : q))
  }, [restoreKey, restoreText])

  const noJudge = !boot.features.verify || !boot.judge
  const reason = verifyDisabledReason
    ? verifyDisabledReason
    : noJudge
      ? 'Verification is unavailable because no judge is configured on this server.'
      : null
  const filled = question.trim() !== ''

  const submit = (e?: FormEvent) => {
    e?.preventDefault()
    if (!filled || busy) return
    onSubmit({
      question: question.trim(),
      mode,
      generator: generator && generator !== defaultGen ? generator : undefined,
      verify: verify && !reason,
    })
    setQuestion('')
  }

  const onKey = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.key === 'Enter' && (e.metaKey || e.ctrlKey) && !e.nativeEvent.isComposing) {
      e.preventDefault()
      submit()
    }
  }

  const optionSummary = [
    mode === 'summarize' && 'Summarize',
    generator !== defaultGen && generator,
  ].filter(Boolean).join(' · ')

  return (
    <div className="space-y-3">
      <Card className="p-4 sm:p-6">
        <form onSubmit={submit}>
          <label htmlFor="ask-question" className="block text-base font-semibold">Question</label>
          <textarea
            ref={input}
            id="ask-question"
            value={question}
            rows={3}
            onChange={(e) => setQuestion(e.target.value)}
            onKeyDown={onKey}
            placeholder={mode === 'answer' ? 'What do you need to know?' : 'What topic should Atlas summarize?'}
            className="mt-3 block w-full resize-y rounded-lg border border-muted/70 bg-bg px-3.5 py-3 text-base leading-relaxed placeholder:text-muted focus-visible:outline-accent"
          />
          <div className="mt-3 flex flex-wrap items-center justify-between gap-2">
            <label className="inline-flex min-h-10 cursor-pointer items-center gap-2 text-sm">
              <input type="checkbox" checked={verify && !reason} disabled={Boolean(reason)}
                aria-describedby={reason ? 'verify-unavailable' : undefined}
                onChange={(e) => setVerify(e.target.checked)}
                className="h-4 w-4 accent-[rgb(var(--accent))]" />
              Verify answer
            </label>
            <div className="flex items-center gap-3">
              <span className="hidden text-xs text-muted md:inline">Ctrl or ⌘ + Enter</span>
              {busy ? (
                <button type="button" onClick={onStop}
                  className="inline-flex h-10 items-center gap-2 rounded-lg border border-border px-4 text-sm font-medium">
                  <Square className="h-3.5 w-3.5 fill-current" aria-hidden="true" />Stop
                </button>
              ) : (
                <button type="submit" disabled={!filled}
                  className="inline-flex h-10 items-center gap-2 rounded-lg bg-accent px-5 text-sm font-semibold text-accent-fg transition hover:opacity-90 disabled:cursor-not-allowed disabled:opacity-50">
                  <ArrowUp className="h-4 w-4" aria-hidden="true" />{mode === 'answer' ? 'Ask' : 'Summarize'}
                </button>
              )}
            </div>
          </div>
          {reason && <p id="verify-unavailable" className="mt-2 text-sm text-muted">{reason}</p>}

          <details className="group mt-4 border-t border-border">
            <summary className="flex min-h-10 cursor-pointer list-none flex-wrap items-center gap-2 pt-2 text-sm text-muted hover:text-text">
              <SlidersHorizontal className="h-4 w-4" aria-hidden="true" />
              <span>Answer settings</span>
              {optionSummary && <span className="font-medium text-text">{optionSummary}</span>}
              <ChevronDown className="h-4 w-4 transition-transform group-open:rotate-180" aria-hidden="true" />
            </summary>
            <div className="mt-3 flex flex-wrap items-end gap-4">
              <fieldset>
                <legend className="mb-1.5 text-sm font-medium">Mode</legend>
                <div className="flex flex-wrap gap-3">
                  {(['answer', 'summarize'] as const).map((m) => (
                    <label key={m} className="flex min-h-9 items-center gap-1.5 text-sm capitalize">
                      <input type="radio" name="answer-mode" checked={mode === m} onChange={() => setMode(m)}
                        className="accent-[rgb(var(--accent))]" />{m}
                    </label>
                  ))}
                </div>
              </fieldset>
              <label className="min-w-0 text-sm font-medium">Generator
                <select value={generator} disabled={boot.generators.length < 2}
                  onChange={(e) => setGenerator(e.target.value)}
                  className="mt-1.5 block h-9 max-w-full rounded-md border border-border bg-surface px-2">
                  {boot.generators.map((g) => (
                    <option key={g.name} value={g.name}>{g.name} ({g.model}){g.is_default ? ' · default' : ''}</option>
                  ))}
                </select>
              </label>
            </div>
            {boot.judge && <p className="mt-3 text-sm text-muted">
              Judge: {boot.judge} · <Link to="/verify" className="text-accent underline">Verify lab</Link>
            </p>}
          </details>
        </form>
      </Card>
      {showExamples && (
        <details className="group">
          <summary className="inline-flex min-h-10 cursor-pointer list-none items-center gap-2 text-sm font-medium text-muted hover:text-text">
            Example questions<ChevronDown className="h-4 w-4 transition-transform group-open:rotate-180" aria-hidden="true" />
          </summary>
          <ul className="divide-y divide-border rounded-lg border border-border bg-surface" aria-label="Example questions">
            {EXAMPLE_QUESTIONS.map((q) => (
              <li key={q}><button type="button" onClick={() => { setQuestion(q); input.current?.focus() }}
                className="block w-full px-4 py-2.5 text-left text-sm hover:text-accent">{q}</button></li>
            ))}
          </ul>
        </details>
      )}
    </div>
  )
}
