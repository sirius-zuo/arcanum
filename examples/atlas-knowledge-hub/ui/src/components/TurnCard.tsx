import { AlertTriangle, Library, Square } from 'lucide-react'
import type { ReactNode } from 'react'
import { useMemo, useState } from 'react'
import './turn-reading.css'
import { Link } from 'react-router-dom'
import type { GenerateMode, VerificationOutcome } from '../api/types'
import type { AskState } from '../state/ask'
import { verifyUnavailableMessage } from '../state/ask'
import { AnswerStream } from './AnswerStream'
import { Card } from './Card'
import { ErrorState } from './ErrorState'
import { PassagePanel } from './PassagePanel'
import type { PassageTarget } from './PassagePanel'
import { VerificationSlot } from './VerificationSlot'

export interface TurnMeta {
  question: string
  mode: GenerateMode
  /** Generator the user picked, if not the default. */
  generator?: string
  verify: boolean
}

export interface VerificationRenderArgs {
  requested: boolean
  verification: VerificationOutcome | null | undefined
  running: boolean
  answer: string
  state: AskState
  onSelectSource: (refId: string, trigger: HTMLButtonElement) => void
}

interface TurnCardProps {
  meta: TurnMeta
  state: AskState
  /** Replaces the default sentence-level verification view. */
  renderVerification?: (args: VerificationRenderArgs) => ReactNode
}

export function formatMs(ms: number | null): string {
  if (ms === null) return '-'
  return ms < 1000 ? `${Math.round(ms)} ms` : `${(ms / 1000).toFixed(1)} s`
}

function Stat({ label, value }: { label: string; value: string }) {
  return (
    <span className="inline-flex items-baseline gap-1.5">
      <span className="text-muted">{label}</span>
      <span className="font-mono text-text">{value}</span>
    </span>
  )
}

export function TurnCard({ meta, state, renderVerification }: TurnCardProps) {
  const [target, setTarget] = useState<PassageTarget | null>(null)
  const passages = state.context?.passages ?? []
  const selectedPassage = target && passages.find((p) => p.ref_id === target.refId)
  const streaming = state.phase === 'streaming'
  const answering = streaming && state.outcome === null
  const outcome = state.outcome
  const evidenceForTarget = state.verification?.status === 'ok' && target
    ? state.verification.sentences.flatMap((sentence) => sentence.claims.flatMap((claim) => claim.evidence)).filter((item) => item.ref_id === target.refId)
    : []

  const cited = useMemo(() => new Set((outcome?.citations ?? []).map((c) => c.ref_id)), [outcome])

  const select = (refId: string, trigger: HTMLElement) => {
    setTarget((t) => ({ refId, trigger, tick: (t?.tick ?? 0) + 1 }))
  }

  const verifyBlocked = verifyUnavailableMessage(state, meta.verify)
  const failedBeforeStart = state.phase === 'error' && state.context === null && state.answer === ''
  const selectEvidenceSource = (refId: string, trigger: HTMLButtonElement) => {
    if (passages.some((passage) => passage.ref_id === refId)) select(refId, trigger)
  }
  const verification = (renderVerification ?? ((a) => <VerificationSlot requested={a.requested} verification={a.verification} running={a.running} answer={a.answer} finished={outcome !== null || state.stopped || state.phase === 'error'} stopped={state.stopped} onSelectSource={a.onSelectSource} />))({
    requested: meta.verify,
    verification: state.verification,
    running: streaming && outcome !== null,
    answer: state.answer,
    state,
    onSelectSource: selectEvidenceSource,
  })

  return (
    <article className="turn-card-container space-y-3 animate-rise" aria-label={`Question: ${meta.question}`}>
      <header className="space-y-1">
        <p className="text-xs font-medium uppercase tracking-wide text-muted">Question</p>
        <h2 className="break-words text-lg font-semibold leading-snug text-text">{meta.question}</h2>
      </header>

      {failedBeforeStart ? (
        <ErrorState
          title={verifyBlocked ? 'Verification is unavailable' : 'Could not generate an answer'}
          message={state.error ?? 'Unknown error'}
          fix={verifyBlocked ? 'Turn off Verify answer to ask without a judge.' : undefined}
        />
      ) : (
        <>
        <div className="turn-reading-grid">
          <Card className="turn-answer min-w-0 space-y-4 p-5">
            <h3 className="text-base font-semibold text-text">Answer</h3>
            {state.answer === '' && streaming ? (
              <p className="text-sm text-muted" role="status">
                {state.context ? 'Generating answer…' : 'Retrieving passages…'}
              </p>
            ) : (
              <AnswerStream text={state.answer} streaming={answering} passages={passages} onSelect={select} />
            )}
            {answering && state.answer !== '' && <p className="text-xs text-muted" role="status">Generating answer…</p>}

            {state.stopped && outcome === null && (
              <p className="flex items-center gap-1.5 text-xs text-muted">
                <Square className="h-3 w-3 fill-current" aria-hidden="true" />
                Stopped. The text above is incomplete.
              </p>
            )}
            {state.phase === 'error' && (
              <div role="alert" className="flex items-start gap-2 rounded-lg border border-v-unsupported/30 bg-v-unsupported/5 px-3 py-2 text-sm">
                <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-v-unsupported" aria-hidden="true" />
                <p>
                  <span className="font-medium">The answer is incomplete.</span> <span className="text-muted">{state.error}</span>
                </p>
              </div>
            )}

            {outcome?.status === 'no_context' && (
              <div className="flex items-start gap-2 rounded-lg border border-border bg-surface-2/60 px-3 py-2 text-sm">
                <Library className="mt-0.5 h-4 w-4 shrink-0 text-accent" aria-hidden="true" />
                <p className="text-muted">
                  Nothing in the collection matched, so the generator was not called. If you have not loaded the sample corpus yet,{' '}
                  <Link to="/library" className="font-medium text-accent underline-offset-2 hover:underline">
                    load it in the Library
                  </Link>
                  .
                </p>
              </div>
            )}

            {outcome && outcome.unknown_refs.length > 0 && (
              <p className="flex items-start gap-1.5 text-xs text-v-partial">
                <AlertTriangle className="mt-px h-3.5 w-3.5 shrink-0" aria-hidden="true" />
                <span>
                  Unknown references: <span className="font-mono">{outcome.unknown_refs.join(', ')}</span>. The model cited ids that match no passage.
                </span>
              </p>
            )}
            {outcome?.stop_reason === 'max_tokens' && (
              <p className="flex items-center gap-1.5 text-xs text-v-partial">
                <AlertTriangle className="h-3.5 w-3.5" aria-hidden="true" />
                The answer hit the token limit and was cut off.
              </p>
            )}

            {verification}

            {(outcome || state.ttft !== null || streaming || state.verification?.status === 'ok') && (
              <details className="border-t border-border pt-3 text-xs">
                <summary className="cursor-pointer font-medium text-muted">Run details</summary>
                <div role="group" aria-label="Run details" className="mt-2 flex flex-wrap items-center gap-x-4 gap-y-1.5">
                  {outcome && <>
                    <Stat label="generation" value={outcome.status} />
                    <Stat label="stop" value={outcome.stop_reason} />
                    <Stat label="tokens in" value={String(outcome.usage.input_tokens ?? '-')} />
                    <Stat label="out" value={String(outcome.usage.output_tokens ?? '-')} />
                    <Stat label="generator" value={`${outcome.generator.name} (${outcome.generator.model})`} />
                  </>}
                  {state.verification?.status === 'ok' && <>
                    <Stat label="judge" value={`${state.verification.judge.name} (${state.verification.judge.model})`} />
                    <Stat label="judge calls" value={String(state.verification.usage.judge_calls)} />
                    <Stat label="judge tokens in" value={String(state.verification.usage.input_tokens ?? '-')} />
                    <Stat label="judge tokens out" value={String(state.verification.usage.output_tokens ?? '-')} />
                  </>}
                  <Stat label="first token" value={formatMs(state.ttft)} />
                  <Stat label="elapsed" value={formatMs(state.elapsed)} />
                </div>
              </details>
            )}
          </Card>

          {target && selectedPassage && (
            <div className="turn-source"><PassagePanel passage={selectedPassage} target={target} evidence={evidenceForTarget} onClose={() => setTarget(null)} /></div>
          )}
        </div>
        {state.context && passages.length > 0 && (
          <details className="mt-3 rounded-lg border border-border bg-surface px-4 py-3">
            <summary className="cursor-pointer text-sm font-medium">All passages ({passages.length})</summary>
            <ol className="mt-3 space-y-2">
              {passages.map((passage) => <li key={passage.ref_id} className="rounded-lg border border-border bg-surface-2/50 p-3">
                <p className="font-mono text-xs font-semibold">{passage.ref_id} · {passage.source_uri} · v{passage.version_num}{cited.has(passage.ref_id) ? ' · cited' : ''}</p>
                <p className="mt-1 whitespace-pre-wrap text-sm text-muted">{passage.text}</p>
                <p className="mt-1 font-mono text-[11px] text-muted">strategies {passage.strategies.join(', ')} · bytes {passage.offset_start}-{passage.offset_end}</p>
              </li>)}
            </ol>
          </details>
        )}
        </>
      )}
    </article>
  )
}
