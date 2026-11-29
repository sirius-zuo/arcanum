import { render, screen } from '@testing-library/react'
import { MemoryRouter } from 'react-router-dom'
import { afterEach, expect, it, vi } from 'vitest'
import { BootstrapProvider } from '../state/bootstrap'
import AskPage from './AskPage'

function openAsk(focusQuestion: boolean, generate = true) {
  vi.stubGlobal('fetch', vi.fn(async () => new Response(JSON.stringify({
    collection: 'halcyon', api_key: 'test', generators: [], judge: null,
    features: { generate, verify: false },
  }))))
  return render(
    <MemoryRouter initialEntries={[{ pathname: '/ask', state: { focusQuestion } }]}>
      <BootstrapProvider><AskPage /></BootstrapProvider>
    </MemoryRouter>,
  )
}
afterEach(() => vi.unstubAllGlobals())

it('focuses the question when arriving from the populated Overview after bootstrap', async () => {
  openAsk(true)
  expect(await screen.findByRole('textbox', { name: 'Question' })).toHaveFocus()
})

it('leaves focus alone on direct entry', async () => {
  openAsk(false)
  expect(await screen.findByRole('textbox', { name: 'Question' })).not.toHaveFocus()
})

it('offers document search when generation is unavailable', async () => {
  openAsk(true, false)
  expect(await screen.findByRole('link', { name: 'Search documents' })).toHaveAttribute('href', '/search')
})
