import { Link, useLocation } from 'react-router-dom'
import { useEffect, useRef, useState } from 'react'
import type { GenerateRequest } from '../api/types'
import { AskForm } from '../components/AskForm'
import type { AskSubmit } from '../components/AskForm'
import { ErrorState } from '../components/ErrorState'
import { HowItWorks } from '../components/HowItWorks'
import { PageHeader } from '../components/PageHeader'
import { TurnCard } from '../components/TurnCard'
import type { TurnMeta } from '../components/TurnCard'
import { routeMeta } from '../routes'
import { useAsk, verifyUnavailableMessage } from '../state/ask'
import { saveAnswer } from '../state/askHistory'
import { useBootstrap } from '../state/bootstrap'
import { useTourSignal } from '../state/tour'

const meta = routeMeta('/ask')

const HOW_ARCANUM = ['POST /api/v1/generate']
const HOW_DEMO: string[] = []

export default function AskPage() {
  const { data: boot } = useBootstrap()
  const location = useLocation()
  const ask = useAsk()
  const signal = useTourSignal()
  const [current, setCurrent] = useState<{ id: string; collection: string; meta: TurnMeta } | null>(null)
  const [verifyBlocked, setVerifyBlocked] = useState<string | null>(null)
  const latest = useRef<HTMLDivElement>(null)
  const announced = useRef<string>()

  const busy = ask.state.phase === 'streaming'

  useEffect(() => {
    if (!current || busy || (!ask.state.answer && !ask.state.outcome)) return
    saveAnswer(current.collection, { id: current.id, meta: current.meta, state: ask.state })
  }, [current, busy, ask.state])

  useEffect(() => {
    if (!current || !current.meta.verify) return
    const message = verifyUnavailableMessage(ask.state, true)
    if (message) setVerifyBlocked(message)
    if (ask.state.verification && announced.current !== current.id) {
      announced.current = current.id
      signal('verified')
    }
  }, [ask.state, current, signal])

  const failedId = ask.state.phase === 'error' ? current?.id : undefined
  const restore = failedId !== undefined && current ? { key: failedId, text: current.meta.question } : null

  const doneId = ask.state.phase === 'done' ? current?.id : undefined
  useEffect(() => {
    if (doneId !== undefined) signal('asked')
  }, [doneId, signal])

  const currentId = current?.id
  useEffect(() => {
    if (currentId !== undefined) latest.current?.scrollIntoView?.({ block: 'start' })
  }, [currentId])

  if (!boot) return null

  const submit = (v: AskSubmit) => {
    const req: GenerateRequest = {
      collection_id: boot.collection,
      mode: v.mode,
      query: v.question,
      generator: v.generator,
      verify: v.verify || undefined,
    }
    const id = `${Date.now()}-${crypto.getRandomValues(new Uint32Array(2)).join('-')}`
    setCurrent({ id, collection: boot.collection, meta: v })
    ask.start(req)
  }

  const generateOff = !boot.features.generate

  return (
    <>
      <PageHeader
        title={meta.label}
        actions={<>
          <Link to="/ask/history" className="inline-flex min-h-9 items-center text-sm font-medium text-accent underline">Q&amp;A History</Link>
          <HowItWorks arcanum={HOW_ARCANUM} demo={HOW_DEMO} />
        </>}
      />

      {generateOff ? (
        <ErrorState
          title="Generation is not available"
          message="This server needs a generator and a chunk registry to answer questions."
          action={<Link to="/search" className="inline-flex min-h-9 items-center text-sm font-medium text-accent underline">Search documents</Link>}
          fix="Check the configured model provider in Overview, then restart Atlas if its settings change."
        />
      ) : (
        <>
          {current && (
            <div ref={latest} className="mb-6 scroll-mt-24">
              <TurnCard key={current.id} meta={current.meta} state={ask.state} />
            </div>
          )}
          <div className="max-w-3xl">
            <AskForm boot={boot} busy={busy} onSubmit={submit} onStop={ask.stop}
              verifyDisabledReason={verifyBlocked} restore={restore} showExamples={!current}
              focusQuestion={location.state?.focusQuestion === true} />
          </div>
        </>
      )}
    </>
  )
}
