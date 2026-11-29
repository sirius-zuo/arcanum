import { describe, expect, it } from 'vitest'
import { render, screen } from '@testing-library/react'
import { MemoryRouter } from 'react-router-dom'
import { Rail } from './Rail'

describe('Rail', () => {
  it('rail_lists_all_routes_in_order', () => {
    render(
      <MemoryRouter>
        <Rail collapsed={false} onToggle={() => undefined} />
      </MemoryRouter>,
    )
    const links = screen.getAllByRole('link').filter((a) => a.getAttribute('data-rail-item') !== null)
    expect(links.map((a) => a.textContent?.trim())).toEqual([
      'Overview',
      'Ask',
      'Search',
      'Library',
      'Context',
      'Verify',
      'Evidence',
      'Graph',
      'Lab',
      'Admin',
      'Connect',
    ])
    expect(links.map((a) => a.getAttribute('href'))).toEqual([
      '/', '/ask', '/search', '/library', '/context', '/verify', '/evidence', '/graph', '/lab', '/admin', '/connect',
    ])
  })

  it('groups destinations in the specified order', () => {
    render(<MemoryRouter><Rail collapsed={false} onToggle={() => undefined} /></MemoryRouter>)
    expect(screen.getByRole('group', { name: 'Workspace' })).toHaveTextContent('OverviewAskSearchLibrary')
    expect(screen.getByRole('group', { name: 'Analysis' })).toHaveTextContent('ContextVerifyEvidenceGraphLab')
    expect(screen.getByRole('group', { name: 'Operations' })).toHaveTextContent('AdminConnect')
  })

  it('collapsed_rail_keeps_accessible_names', () => {
    render(
      <MemoryRouter>
        <Rail collapsed onToggle={() => undefined} />
      </MemoryRouter>,
    )
    expect(screen.getByRole('link', { name: 'Overview' })).toBeInTheDocument()
  })

  it('narrow_menu_keeps_route_labels_when_desktop_rail_is_collapsed', () => {
    render(<MemoryRouter><Rail collapsed menuOpen onToggle={() => undefined} /></MemoryRouter>)
    const dialog = screen.getByRole('dialog', { name: 'Atlas navigation menu' })
    expect(dialog.querySelectorAll('[data-rail-item]')).toHaveLength(11)
    expect(screen.getByRole('link', { name: 'Overview' })).toHaveTextContent('Overview')
    expect(screen.getByRole('link', { name: 'Connect' })).toHaveTextContent('Connect')
  })
})
