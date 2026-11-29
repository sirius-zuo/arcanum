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
import type { AskState } from '../state/ask'
import { useBootstrap } from '../state/bootstrap'
import { useTourSignal } from '../state/tour'

const meta = routeMeta('/ask')

const HOW_ARCANUM = ['POST /api/v1/generate']
const HOW_DEMO: string[] = []

interface PastTurn {
  id: number
  meta: TurnMeta
  state: AskState
}

export default function AskPage() {
  const { data: boot } = useBootstrap()
  const location = useLocation()
  const ask = useAsk()
  const signal = useTourSignal()
  const [past, setPast] = useState<PastTurn[]>([])
  const [current, setCurrent] = useState<{ id: number; meta: TurnMeta } | null>(null)
  const [verifyBlocked, setVerifyBlocked] = useState<string | null>(null)
  const nextId = useRef(1)
  const latest = useRef<HTMLDivElement>(null)
  const announced = useRef(0)

  const busy = ask.state.phase === 'streaming'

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
    if (current) setPast((p) => [...p, { ...current, state: ask.state }])
    const req: GenerateRequest = {
      collection_id: boot.collection,
      mode: v.mode,
      query: v.question,
      generator: v.generator,
      verify: v.verify || undefined,
    }
    setCurrent({ id: nextId.current++, meta: { question: v.question, mode: v.mode, generator: v.generator, verify: v.verify } })
    ask.start(req)
  }

  const generateOff = !boot.features.generate

  return (
    <>
      <PageHeader
        title={meta.label}
        actions={<HowItWorks arcanum={HOW_ARCANUM} demo={HOW_DEMO} />}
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
            <div className="mb-6 space-y-8">
              {[...past, { ...current, state: ask.state }].map((turn) => (
                <div key={turn.id} ref={turn.id === current.id ? latest : undefined} className="scroll-mt-24">
                  <TurnCard meta={turn.meta} state={turn.state} />
                </div>
              ))}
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
