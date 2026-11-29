import { act, fireEvent, render, screen, within } from '@testing-library/react'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { MemoryRouter, useRoutes } from 'react-router-dom'
import { afterEach, expect, it, vi } from 'vitest'
import { router as appRouter } from '../App'
import { BootstrapProvider } from '../state/bootstrap'
import { DOC_ID, evidence, response, sentence } from '../test/verifyFixtures'

const first = 'What was the original rotation interval?'
const second = 'What is the revised interval?'
const answer = 'Rotate every 90 days [P1].'
const quote = 'Employee passwords expire after 90 days.'

function checkedResult(passed: boolean) {
  const verdict = passed ? 'supported' : 'unsupported'
  return {
    status: 'ok',
    ...response({
      verdict: passed ? 'pass' : 'fail', strict_citations: true,
      counts: { supported: Number(passed), unsupported: Number(!passed), uncited_supported: 0, partial: 0, miscited: 0, no_claim: 0 },
      sentences: [sentence(answer, answer, verdict, { cited: ['P1'] }, [{
        text: 'The original interval was 90 days.', supported: passed,
        evidence: passed ? [evidence({ quote, version_num: 1, source_uri: 'policy.md', chunk_id: 'chunk-1', offset_end: quote.length })] : [],
      }])],
    }),
  }
}

function WorkspaceRoutes() {
  return useRoutes(appRouter.routes[0].children!)
}

function openAsk() {
  let stream: ReadableStreamDefaultController<Uint8Array>
  const posts: { path: string; body: unknown }[] = []
  const fetcher = vi.fn(async (path: string, init?: RequestInit) => {
    if (init?.method === 'POST') posts.push({ path, body: JSON.parse(String(init.body)) })
    if (path === '/demo/bootstrap') return Response.json({ collection: 'halcyon', api_key: 'test', generators: [], judge: 'local', features: { generate: true, verify: true } })
    if (path === '/api/v1/generate') return new Response(new ReadableStream<Uint8Array>({ start(controller) { stream = controller } }))
    for (const version of [1, 2]) {
      if (path === `/demo/documents/${DOC_ID}/versions/${version}/text`) {
        return Response.json({ document_id: DOC_ID, version_num: version, status: version === 1 ? 'Superseded' : 'Active', text: version === 1 ? quote : 'The revised interval is 180 days.' })
      }
    }
    throw new Error(`Unexpected request ${path}`)
  })
  vi.stubGlobal('fetch', fetcher)
  render(<BootstrapProvider><QueryClientProvider client={new QueryClient()}>
    <MemoryRouter initialEntries={['/ask']}><WorkspaceRoutes /></MemoryRouter>
  </QueryClientProvider></BootstrapProvider>)
  function emit(type: string, data: unknown) {
    stream.enqueue(new TextEncoder().encode(`event: ${type}\ndata: ${JSON.stringify(data)}\n\n`))
  }
  async function submit(question: string, version: number) {
    fireEvent.change(await screen.findByRole('textbox', { name: 'Question' }), { target: { value: question } })
    fireEvent.click(screen.getByRole('button', { name: 'Ask' }))
    const text = version === 1 ? quote : 'The revised interval is 180 days.'
    await act(async () => {
      emit('context', { passages: [{ ref_id: 'P1', document_id: DOC_ID, version_num: version, source_uri: 'policy.md',
        text, chunk_ids: [`chunk-${version}`], offset_start: 0, offset_end: text.length, strategies: [] }] })
      emit('delta', { text: version === 1 ? answer : 'Rotate every 180 days [P1].' })
    })
  }
  async function finish(verification?: unknown) {
    await act(async () => emit('done', { status: 'ok', citations: [{ ref_id: 'P1' }], unknown_refs: [], stop_reason: 'end_turn',
      usage: {}, generator: { name: 'local', model: 'fixture' } }))
    await act(async () => {
      if (verification !== undefined) emit('verification', verification)
      stream.close()
    })
  }
  return { posts, submit, finish }
}

async function follow(name: string) {
  fireEvent.click(await screen.findByRole('link', { name }))
}

afterEach(() => { sessionStorage.clear(); vi.unstubAllGlobals() })

it('reopens both original P1 sources and their recorded checks without another POST', async () => {
  const { posts, submit, finish } = openAsk()
  expect(await screen.findByRole('link', { name: 'Q&A History' })).toHaveAttribute('href', '/ask/history')
  fireEvent.click(screen.getByRole('checkbox', { name: 'Verify answer' }))
  await submit(first, 1)
  await finish(checkedResult(true))
  const verdict = screen.getByRole('region', { name: 'Overall verdict' }).textContent
  expect(verdict).toMatch(/Verification passed/)
  expect(verdict).toMatch(/Strict citations on/)
  fireEvent.click(screen.getByRole('checkbox', { name: 'Verify answer' }))
  await submit(second, 2)
  expect(screen.getByRole('article')).toHaveAccessibleName(`Question: ${second}`)
  expect(screen.queryByText(first)).toBeNull()
  expect(screen.queryByText(/Rotate every 90 days/)).toBeNull()
  await finish()
  expect(posts).toEqual([
    { path: '/api/v1/generate', body: { collection_id: 'halcyon', mode: 'answer', query: first, verify: true, stream: true } },
    { path: '/api/v1/generate', body: { collection_id: 'halcyon', mode: 'answer', query: second, stream: true } },
  ])

  await follow('Q&A History')
  await follow(first)
  expect(screen.getByRole('article')).toHaveTextContent('Rotate every 90 days')
  expect(screen.getByRole('region', { name: 'Overall verdict' }).textContent).toBe(verdict)
  fireEvent.click(screen.getByText('Sentence checks'))
  fireEvent.click(within(screen.getByTestId('sentence-list')).getByRole('button'))
  const claim = screen.getByRole('region', { name: 'Evidence for the selected sentence' })
  expect(claim).toHaveTextContent(quote)
  expect(claim).toHaveTextContent('chunk-1')
  fireEvent.click(screen.getByRole('button', { name: /P1.*jump to passage/i }))
  const source = screen.getByRole('region', { name: 'Selected source' })
  expect(source).toHaveTextContent('policy.md · v1')
  expect(source).toHaveTextContent(quote)
  expect(await within(source).findByText('Superseded')).toBeVisible()

  await follow('Q&A History')
  await follow(second)
  expect(screen.getByText('Verification was off.')).toBeVisible()
  fireEvent.click(screen.getByRole('button', { name: /P1.*jump to passage/i }))
  const revised = screen.getByRole('region', { name: 'Selected source' })
  expect(revised).toHaveTextContent('policy.md · v2')
  expect(revised).toHaveTextContent('The revised interval is 180 days.')
  expect(await within(revised).findByText('Active')).toBeVisible()
  expect(posts).toHaveLength(2)
})

it.each([
  ['unsupported sentence', checkedResult(false), 'Answer failed verification'],
  ['judge error', { status: 'error', code: 'judge_timeout', message: 'Original judge timed out' }, 'Original judge timed out'],
] as const)('can immediately reopen the first answer with its recorded %s', async (_, verification, expected) => {
  const { posts, submit, finish } = openAsk()
  fireEvent.click(await screen.findByRole('checkbox', { name: 'Verify answer' }))
  await submit(first, 1)
  await finish(verification)
  await follow('Q&A History')
  await follow(first)
  expect(screen.getByRole('article')).toHaveTextContent(expected)
  if (verification.status === 'ok') expect(screen.getByTestId('sentence-list')).toHaveTextContent(/unsupported/i)
  expect(posts).toHaveLength(1)
})
