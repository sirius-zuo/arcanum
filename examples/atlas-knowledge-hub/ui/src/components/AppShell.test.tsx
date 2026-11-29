import { afterEach, describe, expect, it, vi } from 'vitest'
import { render, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { createMemoryRouter, MemoryRouter, Route, Routes, RouterProvider } from 'react-router-dom'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { AppShell } from './AppShell'
import { BootstrapProvider } from '../state/bootstrap'
import { ThemeProvider } from '../state/theme'
import { PageHeader } from './PageHeader'

describe('AppShell', () => {
  afterEach(() => {
    vi.unstubAllGlobals()
  })

  it('shell_exposes_banner_navigation_and_main_landmarks_and_bootstrap_error', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(new Response('{}', { status: 500 })))
    const router = createMemoryRouter([{ path: '/', element: <AppShell />, children: [{ index: true, element: <p>page</p> }] }])
    render(
      <ThemeProvider>
        <BootstrapProvider>
          <QueryClientProvider client={new QueryClient()}>
            <RouterProvider router={router} />
          </QueryClientProvider>
        </BootstrapProvider>
      </ThemeProvider>,
    )
    expect(screen.getByRole('banner')).toBeInTheDocument()
    expect(screen.getByRole('navigation', { name: 'Primary' })).toBeInTheDocument()
    expect(screen.getByRole('link', { name: 'Skip to main content' })).toHaveAttribute('href', '#main-content')
    expect(screen.getByRole('button', { name: 'Menu' })).toBeInTheDocument()
    expect(screen.getByRole('main')).toBeInTheDocument()
    expect(await screen.findByText('Atlas could not reach its server')).toBeInTheDocument()
  })

  it('escape_closes_menu_and_returns_focus_to_menu_button', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(new Response('{}', { status: 500 })))
    const router = createMemoryRouter([{ path: '/', element: <AppShell />, children: [{ index: true, element: <PageHeader title="Overview" /> }] }])
    render(<ThemeProvider><BootstrapProvider><QueryClientProvider client={new QueryClient()}><RouterProvider router={router} /></QueryClientProvider></BootstrapProvider></ThemeProvider>)
    const user = userEvent.setup()
    const trigger = screen.getByRole('button', { name: 'Menu' })
    await user.click(trigger)
    expect(screen.getByRole('dialog', { name: 'Atlas navigation menu' })).toBeInTheDocument()
    await user.keyboard('{Control>}k{/Control}')
    expect(screen.queryByRole('dialog', { name: 'Command palette' })).not.toBeInTheDocument()
    await user.keyboard('{Escape}')
    expect(screen.queryByRole('dialog', { name: 'Atlas navigation menu' })).not.toBeInTheDocument()
    await waitFor(() => expect(trigger).toHaveFocus())
  })

  it('navigation_moves_focus_to_destination_heading', async () => {
    vi.stubGlobal('fetch', vi.fn().mockImplementation((input: RequestInfo | URL) => String(input).includes('/demo/bootstrap')
      ? new Response(JSON.stringify({ api_key: 'test', collection: 'test', orchestration_mode: 'serial', generators: [], judge: null, anthropic_enabled: false, ollama_url: '', mcp_port: 0, features: { context: false, generate: false, verify: false, evidence: false, experiments: false, gc: false } }))
      : new Response('{}', { status: 500 })))
    render(<ThemeProvider><BootstrapProvider><QueryClientProvider client={new QueryClient()}><MemoryRouter><Routes><Route path="/" element={<AppShell />}><Route index element={<PageHeader title="Overview" />} /><Route path="ask" element={<PageHeader title="Ask" />} /></Route></Routes></MemoryRouter></QueryClientProvider></BootstrapProvider></ThemeProvider>)
    const user = userEvent.setup()
    await user.click(screen.getByRole('button', { name: 'Menu' }))
    await user.click(screen.getByRole('dialog', { name: 'Atlas navigation menu' }).querySelector('a[href="/ask"]')!)
    const heading = await screen.findByRole('heading', { name: 'Ask' })
    await waitFor(() => expect(heading).toHaveFocus())
  })

  it('selecting_current_route_moves_focus_off_the_unmounted_menu_link', async () => {
    vi.stubGlobal('fetch', vi.fn().mockImplementation((input: RequestInfo | URL) => String(input).includes('/demo/bootstrap')
      ? new Response(JSON.stringify({ api_key: 'test', collection: 'test', orchestration_mode: 'serial', generators: [], judge: null, anthropic_enabled: false, ollama_url: '', mcp_port: 0, features: { context: false, generate: false, verify: false, evidence: false, experiments: false, gc: false } }))
      : new Response('{}', { status: 500 })))
    const router = createMemoryRouter([{ path: '/', element: <AppShell />, children: [{ index: true, element: <PageHeader title="Overview" /> }] }])
    render(<ThemeProvider><BootstrapProvider><QueryClientProvider client={new QueryClient()}><RouterProvider router={router} /></QueryClientProvider></BootstrapProvider></ThemeProvider>)
    const user = userEvent.setup()
    await user.click(screen.getByRole('button', { name: 'Menu' }))
    await user.click(screen.getByRole('dialog', { name: 'Atlas navigation menu' }).querySelector('a[href="/"]')!)
    await waitFor(() => expect(screen.getByRole('heading', { name: 'Overview' })).toHaveFocus())
    expect(screen.queryByRole('dialog', { name: 'Atlas navigation menu' })).not.toBeInTheDocument()
  })
})
