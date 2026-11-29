import { useEffect, useRef } from 'react'
import { useSourceText } from '../api/evidence'
import type { ClaimEvidence, ContextPassage } from '../api/types'
import { SourceViewer } from './SourceViewer'

export interface PassageTarget {
  refId: string
  trigger: HTMLElement
  tick: number
}

interface PassagePanelProps {
  passage: ContextPassage
  target: PassageTarget
  evidence: ClaimEvidence[]
  onClose: () => void
}

export function PassagePanel({ passage, target, evidence, onClose }: PassagePanelProps) {
  const heading = useRef<HTMLHeadingElement>(null)
  const canonical = useSourceText(passage.document_id, passage.version_num)
  const status = canonical.isError ? undefined : canonical.data?.status
  const versionLabel = status ?? (canonical.isPending ? 'Checking version…' : 'Version status unavailable')

  useEffect(() => {
    heading.current?.focus()
  }, [target.tick])

  function close() {
    onClose()
    target.trigger.focus()
  }

  return (
    <aside role="region" aria-label="Selected source"
      className="min-w-0 self-start rounded-card border border-border bg-surface p-4 sm:p-5"
      onKeyDown={(event) => {
        if (event.key === 'Escape') {
          event.preventDefault()
          event.stopPropagation()
          close()
        }
      }}>
      <header className="flex flex-wrap items-center justify-between gap-2">
        <span className="text-sm font-medium text-accent">Cited passage · {passage.ref_id}</span>
        <button type="button" onClick={close} className="min-h-8 rounded-md border border-border px-2.5 text-sm hover:bg-surface-2">Close source</button>
      </header>
      <h3 ref={heading} tabIndex={-1} className="mt-4 break-words text-base font-semibold [overflow-wrap:anywhere]">
        {passage.source_uri} · v{passage.version_num}
      </h3>
      <p className="mt-1 flex flex-wrap items-center gap-2 text-sm text-muted">
        <span className={status === 'Superseded' || status === 'Deleted' ? 'rounded bg-v-partial/10 px-2 py-0.5 font-medium text-vink-partial' : ''}>
          {versionLabel}
        </span>
        {passage.page != null && <span>Page {passage.page}</span>}
        {passage.section && <span className="break-words [overflow-wrap:anywhere]">{passage.section}</span>}
      </p>
      <section aria-label="Cited passage"><blockquote className="my-4 whitespace-pre-wrap border-l-2 border-accent bg-accent/5 px-3 py-2 text-[15px] leading-relaxed [overflow-wrap:anywhere]">
        {passage.text}
      </blockquote></section>
      <details className="border-t border-border">
        <summary className="cursor-pointer py-2 text-sm font-medium">Canonical source</summary>
        <SourceViewer documentId={passage.document_id} version={passage.version_num}
          start={passage.offset_start} end={passage.offset_end} showVersionStatus={false} />
      </details>
      {evidence.length > 0 && <details className="border-t border-border">
        <summary className="cursor-pointer py-2 text-sm font-medium">Verification evidence</summary>
        {evidence.map((item, index) => <div key={index} className="mb-3 space-y-1 text-sm">
          <p className="font-medium">{item.quote_matched ? 'Quote matched' : 'Quote not matched'}</p>
          {item.quote && <blockquote className="border-l-2 border-border pl-2 [overflow-wrap:anywhere]">{item.quote}</blockquote>}
          <p className="text-muted">Version at verification: {item.version_status}</p>
          {!item.quote_matched && <p className="text-vink-partial">The judge’s quote could not be located within the passage.</p>}
        </div>)}
      </details>}
      <details className="border-t border-border">
        <summary className="cursor-pointer py-2 text-sm font-medium">Source details</summary>
        <dl className="grid gap-2 pb-2 text-sm">
          <div><dt className="text-muted">UTF-8 byte range</dt><dd className="font-mono">[{passage.offset_start}, {passage.offset_end})</dd></div>
          <div><dt className="text-muted">Chunk IDs</dt><dd className="break-all font-mono text-xs">{passage.chunk_ids.join(', ') || 'Unavailable'}</dd></div>
          <div><dt className="text-muted">Retrieval strategies</dt><dd>{passage.strategies.join(', ') || 'Unavailable'}</dd></div>
        </dl>
      </details>
    </aside>
  )
}
