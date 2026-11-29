import clsx from 'clsx'
import { AlertTriangle, FileText } from 'lucide-react'
import { useEffect, useId, useState } from 'react'
import type { ContextPassage } from '../api/types'

interface CitationChipProps {
  refId: string
  /** The passage this id resolves to in the context; absent for unknown refs. */
  passage?: ContextPassage
  onSelect: (refId: string, trigger: HTMLButtonElement) => void
}

/** An inline `[P1]` marker: click jumps to the passage, hover or focus shows where it points. */
export function CitationChip({ refId, passage, onSelect }: CitationChipProps) {
  const tipId = useId()
  const [offset, setOffset] = useState<{ left: number; below: boolean } | null>(null)
  const open = offset !== null
  function explain(button: HTMLButtonElement) {
    const rect = button.getBoundingClientRect()
    const width = Math.min(256, window.innerWidth - 32)
    const left = Math.max(16, Math.min(rect.left, window.innerWidth - width - 16))
    setOffset({ left: left - rect.left, below: rect.top < 112 })
  }
  useEffect(() => {
    if (!open) return
    const hide = () => setOffset(null)
    window.addEventListener('resize', hide)
    window.addEventListener('scroll', hide, true)
    return () => {
      window.removeEventListener('resize', hide)
      window.removeEventListener('scroll', hide, true)
    }
  }, [open])
  const unknown = !passage
  const background = refId.startsWith('S')
  const label = passage ? `${refId}, ${passage.source_uri}, jump to passage` : `${refId}, unknown reference`

  return (
    <span className="group relative mx-0.5 inline-block align-baseline">
      <button
        type="button"
        data-state={unknown ? 'unknown' : 'known'}
        aria-label={label}
        aria-describedby={tipId}
        onFocus={(e) => explain(e.currentTarget)}
        onMouseEnter={(e) => explain(e.currentTarget)}
        onMouseLeave={() => setOffset(null)}
        onBlur={() => setOffset(null)}
        onKeyDown={(e) => { if (e.key === 'Escape') setOffset(null) }}
        onClick={(event) => {
          if (passage) {
            setOffset(null)
            onSelect(refId, event.currentTarget)
          } else {
            explain(event.currentTarget)
          }
        }}
        className={clsx(
          'inline-flex min-h-6 min-w-6 items-center justify-center gap-0.5 rounded-md px-1.5 font-mono text-[11px] font-medium leading-5 transition',
          unknown
            ? 'cursor-help border border-dashed border-v-partial/60 bg-v-partial/10 text-v-partial'
            : 'cursor-pointer bg-accent/10 text-accent hover:bg-accent/20',
        )}
      >
        {unknown && <AlertTriangle className="h-3 w-3" aria-hidden="true" />}
        {refId}
      </button>
      <span
        id={tipId}
        role="tooltip"
        style={offset ? { left: offset.left } : undefined}
        className={clsx(
          open ? 'absolute z-30 w-64 max-w-[calc(100vw-2rem)] rounded-lg border border-border bg-surface p-2.5 text-left font-sans text-xs font-normal normal-case leading-snug text-text shadow-lift' : 'sr-only',
          open && (offset.below ? 'top-full mt-1.5' : 'bottom-full mb-1.5'),
        )}
      >
        {passage ? (
          <>
            <span className="flex items-center gap-1.5 font-medium">
              <FileText className="h-3.5 w-3.5 shrink-0 text-accent" aria-hidden="true" />
              <span className="break-all">{passage.source_uri}</span>
            </span>
            <span className="mt-1 block font-mono text-[11px] text-muted">
              v{passage.version_num} · bytes {passage.offset_start}-{passage.offset_end}
            </span>
          </>
        ) : (
          <span className="text-v-partial">
            {background
              ? `${refId} is a background summary. Generate cannot resolve background ids to a source, so it is listed as an unknown reference.`
              : `No passage ${refId} exists in this answer's context. The model cited something it was not given.`}
          </span>
        )}
      </span>
    </span>
  )
}
