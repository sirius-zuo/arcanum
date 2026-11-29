import { afterEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, render, screen } from '@testing-library/react'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { createClient } from '../api/client'
import { ANSWER, response } from '../test/verifyFixtures'
import { MemoryRouter } from 'react-router-dom'
import { TurnCard } from './TurnCard'
import { INITIAL_ASK } from '../state/ask'
import type { AskState } from '../state/ask'
import type { ContextResponse, GenerateDone } from '../api/types'

vi.mock('../state/bootstrap', () => ({
  useBootstrap: () => ({ data: { collection: 'halcyon' }, client: createClient(() => 'k') }),
}))

afterEach(() => vi.unstubAllGlobals())

const done = (over: Partial<GenerateDone> = {}): GenerateDone => ({
  status: 'ok',
  citations: [],
  unknown_refs: [],
  stop_reason: 'end_turn',
  usage: { input_tokens: 10, output_tokens: 5 },
  generator: { name: 'local', model: 'qwen2.5' },
  ...over,
})

const ctx = { passages: [], background: [] } as unknown as ContextResponse

function show(state: Partial<AskState>, verify = false) {
  return render(
    <QueryClientProvider client={new QueryClient()}>
      <MemoryRouter>
        <TurnCard meta={{ question: 'q?', mode: 'answer', verify }} state={{ ...INITIAL_ASK, phase: 'done', ...state }} />
      </MemoryRouter>
    </QueryClientProvider>,
  )
}

describe('TurnCard', () => {
  it('no_context_shows_the_message_and_a_corpus_hint', () => {
    show({ answer: 'No relevant information was found.', context: ctx, outcome: done({ status: 'no_context' }), verification: null }, true)
    expect(screen.getByText('No relevant information was found.')).toBeInTheDocument()
    expect(screen.getByRole('link', { name: /load it in the library/i })).toBeInTheDocument()
  })

  it('judge_failure_shows_a_banner_and_keeps_the_answer', () => {
    show(
      { answer: 'Sixty days [P9].', context: ctx, outcome: done({ unknown_refs: ['P9'] }), verification: { status: 'error', code: 'judge_timeout', message: 'judge timed out' } },
      true,
    )
    expect(screen.getByText(/Sixty days/)).toBeInTheDocument()
    expect(screen.getByRole('alert')).toHaveTextContent(/judge timed out/)
    expect(screen.getByText(/unknown references/i)).toHaveTextContent('P9')
    expect(screen.getByRole('button', { name: /P9.*unknown/i })).toBeInTheDocument()
  })

  it('pre_stream_verify_503_shows_the_exact_server_message', () => {
    show({ phase: 'error', error: 'verification requires a configured judge', errorStatus: 503 }, true)
    expect(screen.getByRole('alert')).toHaveTextContent('verification requires a configured judge')
    expect(screen.getByText('Verification is unavailable')).toBeInTheDocument()
  })

  it('keeps_generation_model_and_timings_under_run_details_without_a_verdict', () => {
    show({ answer: 'Hi', context: ctx, outcome: done(), ttft: 420, elapsed: 2300 })
    expect(screen.queryByText(/^Verified:/)).toBeNull()
    const details = screen.getByText('Run details').closest('details')!
    expect(details).toHaveTextContent('end_turn')
    expect(details).toHaveTextContent('tokens in10')
    expect(details).toHaveTextContent('out5')
    expect(details).toHaveTextContent('local (qwen2.5)')
    expect(details).toHaveTextContent('420 ms')
    expect(details).toHaveTextContent('2.3 s')
  })

  it('verification_ok_renders_the_overall_verdict_and_underlined_sentences', () => {
    show({ answer: ANSWER, context: ctx, outcome: done(), verification: { status: 'ok', ...response() } }, true)
    expect(screen.getByText(/Answer failed verification/)).toBeInTheDocument()
    expect(screen.getAllByText('Run details')).toHaveLength(1)
    const sentences = screen.getByTestId('sentence-list')
    expect(sentences).toHaveTextContent('日本語 is fine.')
    expect(screen.getAllByRole('button', { name: /Unsupported/ })).toHaveLength(1)
    fireEvent.click(screen.getByRole('button', { name: /It also carries 80 kg/ }))
    expect(screen.getByText('carries 80 kg')).toBeInTheDocument()
  })

  it('presents the question and answer as headings with the result before one run-details section', () => {
    show({ answer: 'A clear answer.', context: ctx, outcome: done(), verification: { status: 'ok', ...response() } }, true)
    expect(screen.getByRole('heading', { name: 'q?' })).toBeInTheDocument()
    expect(screen.getByRole('heading', { name: 'Answer' })).toBeInTheDocument()
    const answer = screen.getByRole('heading', { name: 'Answer' }).closest('.turn-answer')!
    expect(answer.textContent!.indexOf('Answer failed verification')).toBeLessThan(answer.textContent!.indexOf('Run details'))
    expect(answer.querySelectorAll('summary').length).toBeGreaterThan(0)
    expect(screen.getAllByText('Run details')).toHaveLength(1)
  })

  it('labels a failed verification request as a run error, distinct from a failed check result', () => {
    show({ answer: 'Answer remains visible.', context: ctx, outcome: done(), verification: { status: 'error', code: 'judge_timeout', message: 'timed out' } }, true)
    expect(screen.getByText(/Could not run verification/)).toBeInTheDocument()
    expect(screen.queryByText(/Answer failed verification/)).toBeNull()
  })

  it('returns_focus_to_the_source_control_in_a_later_selected_sentence', () => {
    const passage = { ref_id: 'P1', document_id: 'd1', version_num: 2, source_uri: 'policy.md', snapshot_uri: 's', canonical_uri: null, section: null, page: null, offset_start: 0, offset_end: 8, text: '90 days', chunk_ids: ['c1'], strategies: ['vector'], score: 0.1 }
    const checked = response({ sentences: response().sentences.map((sentence, index) => index === 1 ? { ...sentence, claims: [{ text: 'carries 80 kg', supported: false, evidence: [{ ref_id: 'P1', chunk_id: 'c1', document_id: 'd1', version_num: 2, version_status: 'superseded', source_uri: 'policy.md', offset_start: 0, offset_end: 8, quote: '90 days', quote_matched: true }] }] } : sentence) })
    show({ answer: ANSWER, context: { passages: [passage], background: [] } as unknown as ContextResponse, outcome: done(), verification: { status: 'ok', ...checked } }, true)
    fireEvent.click(screen.getByRole('button', { name: /It also carries 80 kg/ }))
    const sourceButton = screen.getByRole('button', { name: /open cited source/i })
    fireEvent.click(sourceButton)
    const source = screen.getByRole('region', { name: /selected source/i })
    expect(source).toHaveTextContent('superseded')
    fireEvent.keyDown(source, { key: 'Escape' })
    expect(document.activeElement).toBe(sourceButton)
  })

  it('verification_requested_but_missing_shows_a_notice', () => {
    show({ answer: 'Sixty days [P1].', context: ctx, outcome: done() }, true)
    expect(screen.getByRole('status')).toHaveTextContent(/verification was requested but no result arrived/i)
  })

  it('stop_after_done_does_not_claim_the_answer_is_incomplete', () => {
    show({ phase: 'idle', stopped: true, answer: 'Sixty days.', context: ctx, outcome: done() })
    expect(screen.queryByText(/text above is incomplete/i)).toBeNull()
  })

  it('opens_a_turn_scoped_source_pane_and_restores_focus_to_the_activated_citation', async () => {
    const passage = { ref_id: 'P1', document_id: 'doc-1', version_num: 1, source_uri: 'policy.md', snapshot_uri: 's', canonical_uri: null, section: null, page: null, offset_start: 0, offset_end: 8, text: '90 days', chunk_ids: ['c1'], strategies: ['vector'], score: 0.1 }
    const context = { passages: [passage], background: [] } as unknown as ContextResponse
    show({ answer: 'See [P1] again [P1].', context, outcome: done({ citations: [{ ref_id: 'P1', document_id: 'doc-1', version_num: 1, source_uri: 'policy.md', offset_start: 0, offset_end: 8, answer_spans: [[4, 8]], chunk_ids: ['c1'] }] }) })
    const citations = screen.getAllByRole('button', { name: /P1.*policy.md/i })
    const citation = citations[1]
    fireEvent.click(citation)
    const pane = await screen.findByRole('region', { name: /selected source/i })
    expect(screen.getByRole('region', { name: 'Cited passage' })).toHaveTextContent('90 days')
    expect(document.activeElement).toHaveTextContent('policy.md')
    expect(pane).toHaveTextContent('policy.md')
    expect(pane).toHaveTextContent('90 days')
    expect(document.activeElement).toHaveTextContent('policy.md')
    fireEvent.keyDown(pane, { key: 'Escape' })
    expect(screen.queryByRole('region', { name: /selected source/i })).toBeNull()
    expect(document.activeElement).toBe(citation)
  })

  it('resolves_the_same_passage_id_within_each_owning_turn', async () => {
    const makePassage = (documentId: string, sourceUri: string) => ({ ref_id: 'P1', document_id: documentId, version_num: 1, source_uri: sourceUri, snapshot_uri: 's', canonical_uri: null, section: null, page: null, offset_start: 0, offset_end: 4, text: sourceUri, chunk_ids: ['c1'], strategies: [], score: 0.1 })
    const first = { ...INITIAL_ASK, phase: 'done' as const, answer: '[P1]', context: { passages: [makePassage('d1', 'first.md')], background: [] } as unknown as ContextResponse, outcome: done() }
    const second = { ...first, answer: '[P1]', context: { passages: [makePassage('d2', 'second.md')], background: [] } as unknown as ContextResponse }
    render(<QueryClientProvider client={new QueryClient()}><MemoryRouter>
      <TurnCard meta={{ question: 'first?', mode: 'answer', verify: false }} state={first} />
      <TurnCard meta={{ question: 'second?', mode: 'answer', verify: false }} state={second} />
    </MemoryRouter></QueryClientProvider>)
    const chips = screen.getAllByRole('button', { name: /P1.*jump to passage/i })
    fireEvent.click(chips[0])
    expect(screen.getAllByRole('region', { name: /selected source/i })[0]).toHaveTextContent('first.md')
    fireEvent.click(chips[1])
    expect(screen.getAllByRole('region', { name: /selected source/i })[1]).toHaveTextContent('second.md')
  })

  it('duplicate_citation_markers_do_not_collide', () => {
    const spy = vi.spyOn(console, 'error').mockImplementation(() => {})
    show({ answer: 'Both say so [P1, P1].', context: ctx, outcome: done() })
    expect(spy.mock.calls.flat().join(' ')).not.toMatch(/same key/i)
    spy.mockRestore()
  })
})
