import { afterEach, describe, expect, it, vi } from 'vitest'
import { render, screen, waitFor } from '@testing-library/react'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { createClient } from '../api/client'
import { byteSpan, DOC_ID } from '../test/verifyFixtures'
import { SourceViewer } from './SourceViewer'

vi.mock('../state/bootstrap', () => ({
  useBootstrap: () => ({ data: { collection: 'halcyon' }, client: createClient(() => 'k') }),
}))

afterEach(() => vi.unstubAllGlobals())

const TEXT = 'Café 日本語 policy: 180 days, MFA mandatory'

function stubText(text: string, status = 200, versionStatus = 'Active') {
  vi.stubGlobal(
    'fetch',
    vi.fn(async () =>
      status === 200
        ? new Response(JSON.stringify({ document_id: DOC_ID, version_num: 1, source_uri: 'p.md', status: versionStatus, mime_type: 'text/markdown', text }), { status })
        : new Response(JSON.stringify({ error: 'not found' }), { status }),
    ),
  )
}

function show(start: number, end: number) {
  return render(
    <QueryClientProvider client={new QueryClient()}>
      <SourceViewer documentId={DOC_ID} version={1} start={start} end={end} />
    </QueryClientProvider>,
  )
}

describe('SourceViewer', () => {
  it('highlights_byte_range_in_multibyte_text', async () => {
    stubText(TEXT)
    const [s, e] = byteSpan(TEXT, '180 days')
    expect(s).toBeGreaterThan('Café 日本語 policy: '.length) // bytes, not UTF-16 indices
    show(s, e)
    const mark = await screen.findByTestId('source-highlight')
    expect(mark.textContent).toBe('180 days')
    expect(screen.getByRole('region', { name: /source text/i })).toHaveTextContent(TEXT)
    expect(screen.getByText(/version status: Active/i)).toBeInTheDocument()
  })

  it('highlights_a_range_at_the_very_end_and_a_four_byte_character', async () => {
    const text = 'start 😀 end'
    stubText(text)
    const [s, e] = byteSpan(text, '😀 end')
    show(s, e)
    expect((await screen.findByTestId('source-highlight')).textContent).toBe('😀 end')
  })

  it('uses_the_returned_superseded_and_unknown_version_status', async () => {
    stubText(TEXT, 200, 'Superseded')
    show(0, 3)
    expect(await screen.findByText(/version status: Superseded/i)).toBeInTheDocument()
  })

  it('uses_an_unknown_returned_version_status', async () => {
    stubText(TEXT, 200, 'Deleted')
    show(0, 3)
    expect(await screen.findByText(/version status: Deleted/i)).toBeInTheDocument()
  })

  it('refreshes the status when an earlier version is reopened after an update', async () => {
    const client = new QueryClient()
    const source = <QueryClientProvider client={client}>
      <SourceViewer documentId={DOC_ID} version={1} start={0} end={3} />
    </QueryClientProvider>
    stubText(TEXT)
    const first = render(source)
    await screen.findByText(/version status: Active/i)
    first.unmount()
    stubText(TEXT, 200, 'Superseded')
    render(source)
    expect(await screen.findByText(/version status: Superseded/i)).toBeInTheDocument()
    expect(screen.getByRole('region', { name: /source text/i })).toHaveTextContent(TEXT)
  })

  it('shows_an_error_state_when_v1_text_is_missing_without_requesting_a_newer_version', async () => {
    const fetcher = vi.fn(async (input: RequestInfo | URL) => {
      expect(String(input)).toContain('/versions/1/text')
      expect(String(input)).not.toContain('/versions/2/text')
      return new Response(JSON.stringify({ error: 'not found' }), { status: 404 })
    })
    vi.stubGlobal('fetch', fetcher)
    show(0, 3)
    await waitFor(() => expect(screen.getByRole('alert')).toHaveTextContent(/source text/i))
    expect(fetcher).toHaveBeenCalledTimes(1)
  })
})
