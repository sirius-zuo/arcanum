import { Menu } from 'lucide-react'
import { Chip } from './Chip'
import { HealthPill } from './HealthPill'
import { ThemeToggle } from './ThemeToggle'
import { TourLauncher } from './TourLauncher'
import { useBootstrap } from '../state/bootstrap'
import type { RefObject } from 'react'

export function TopBar({ onMenu, menuOpen, menuTriggerRef }: { onMenu: () => void; menuOpen: boolean; menuTriggerRef: RefObject<HTMLButtonElement> }) {
  const { data } = useBootstrap()
  return (
    <header className="sticky top-0 z-10 flex min-h-16 flex-wrap items-center justify-between gap-2 border-b border-border bg-bg/90 px-4 py-2 backdrop-blur sm:px-8">
      <div className="flex min-w-0 items-center gap-2 text-sm">
        <button ref={menuTriggerRef} type="button" onClick={onMenu} className="atlas-menu-trigger mr-1 flex min-h-10 items-center gap-2 rounded-lg border border-border bg-surface px-3 text-sm font-medium text-text hover:bg-surface-2" aria-haspopup="dialog" aria-expanded={menuOpen}>
          <Menu className="h-4 w-4" aria-hidden="true" />Menu
        </button>
        <span className="text-muted">Collection</span>
        {data ? <Chip tone="accent" mono>{data.collection}</Chip> : <span className="h-5 w-16 animate-pulse rounded-md bg-surface-2" aria-hidden="true" />}
      </div>
      <div className="flex min-w-0 flex-wrap items-center justify-end gap-2">
        <HealthPill />
        <TourLauncher />
        <ThemeToggle />
      </div>
    </header>
  )
}
