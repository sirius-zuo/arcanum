import { describe, expect, it } from 'vitest'
import { render, screen } from '@testing-library/react'
import { PageHeader } from './PageHeader'

describe('PageHeader', () => {
  it('hides_route_sequence_eyebrow_and_exposes_focusable_heading', () => {
    render(<PageHeader eyebrow="4 / Verify" title="Verify" description="Check a claim against its source." />)
    expect(screen.queryByText('4 / Verify')).not.toBeInTheDocument()
    expect(screen.getByRole('heading', { name: 'Verify' })).toHaveAttribute('tabindex', '-1')
    expect(screen.getByText('Check a claim against its source.')).toBeInTheDocument()
  })
})
