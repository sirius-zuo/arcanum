import { beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, render, screen } from '@testing-library/react'
import { MemoryRouter, useLocation } from 'react-router-dom'
import type { DemoHealth, Library } from '../api/types'
import OverviewPage from './OverviewPage'

type Query<T> = { data?: T; isError?: boolean; error?: Error; refetch: () => void }
const state = vi.hoisted(() => ({
  health: { refetch: vi.fn() } as Query<DemoHealth>,
  library: { refetch: vi.fn() } as Query<Library>,
  generate: true, ops: [] as { operation_id: string }[], done: 0,
  load: { isPending: false, mutate: vi.fn() },
}))
vi.mock('../state/bootstrap', () => ({
  useBootstrap: () => ({ data: { collection: 'halcyon', generators: [], features: { generate: state.generate } } }),
}))
vi.mock('../api/library', () => ({
  useHealth: () => state.health, useLibrary: () => state.library, useLoadSamples: () => state.load,
}))
vi.mock('../api/ingest', () => ({ useTerminalCount: () => ({ done: state.done, total: state.ops.length }) }))
vi.mock('../state/operations', () => ({ useOperations: () => ({ ops: state.ops }) }))

function Page() {
  const location = useLocation()
  if (location.pathname === '/ask') return <p>Focus question: {String(location.state?.focusQuestion)}</p>
  return <OverviewPage />
}
const ui = () => <MemoryRouter><Page /></MemoryRouter>
const document = { source_uri: 'policy.md', document_id: '1', chunks: 2, versions: [] }

describe('Overview collection states', () => {
  beforeEach(() => {
    state.health = { data: { ready: true, checks: [] }, refetch: vi.fn() }
    state.library = { data: { collection: 'halcyon', documents: [] }, refetch: vi.fn() }
    state.generate = true
    state.load = { isPending: false, mutate: vi.fn() }
    state.ops = []
    state.done = 0
  })

  it('waits for the count and gives an error priority over another pending request', () => {
    state.library.data = undefined
    const view = render(ui())
    expect(screen.getByRole('status')).toHaveTextContent('Checking collection')
    expect(screen.queryByRole('button', { name: 'Load sample corpus' })).toBeNull()
    state.health.isError = true
    state.health.error = new Error('Offline')
    view.rerender(ui())
    fireEvent.click(screen.getByRole('button', { name: 'Retry health check' }))
    expect(state.health.refetch).toHaveBeenCalledOnce()
    expect(state.library.refetch).not.toHaveBeenCalled()
  })

  it('keeps a failed readiness check visible', () => {
    state.health.data = { ready: false, checks: [{ id: 'model', label: 'Chat model', ok: false, detail: 'Offline', fix: 'Start the model' }] }
    render(ui())
    expect(screen.getByRole('status')).toHaveTextContent('Chat model')
    expect(screen.getByText('Start the model')).toBeVisible()
    expect(screen.queryByRole('button', { name: 'Load sample corpus' })).toBeNull()
  })

  it('offers progress during submission and until every tracked operation finishes', () => {
    const view = render(ui())
    fireEvent.click(screen.getByRole('button', { name: 'Load sample corpus' }))
    state.load.isPending = true
    view.rerender(ui())
    expect(screen.queryByRole('button', { name: 'Load sample corpus' })).toBeNull()
    expect(state.load.mutate).toHaveBeenCalledOnce()
    state.load.isPending = false
    state.ops = [{ operation_id: 'op1' }, { operation_id: 'op2' }]
    state.done = 1
    state.library.data!.documents = [document]
    view.rerender(ui())
    expect(screen.getByRole('link', { name: 'View ingestion' })).toHaveAttribute('href', '/library')
    expect(screen.getByRole('status')).toHaveTextContent('1/2 operations finished')
    state.done = 2
    view.rerender(ui())
    fireEvent.click(screen.getByRole('link', { name: 'Ask a question' }))
    expect(screen.getByText('Focus question: true')).toBeInTheDocument()
  })

  it('checks confirmed documents after a terminal failure', () => {
    state.ops = [{ operation_id: 'failed' }]
    state.done = 1
    render(ui())
    expect(screen.getByRole('button', { name: 'Load sample corpus' })).toBeVisible()
  })

  it('leads with Search when generation is unavailable and keeps capabilities collapsed', () => {
    state.generate = false
    state.library.data!.documents = [document]
    render(ui())
    expect(screen.getByRole('link', { name: 'Search documents' })).toHaveAttribute('href', '/search')
    expect(screen.getByText('Explore capabilities').closest('details')).not.toHaveAttribute('open')
    expect(screen.queryByRole('link', { name: 'Ask a question' })).toBeNull()
  })
})
