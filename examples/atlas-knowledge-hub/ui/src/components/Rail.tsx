import { useEffect, useRef } from 'react'
import clsx from 'clsx'
import { PanelLeftClose, PanelLeftOpen, X } from 'lucide-react'
import { NavLink } from 'react-router-dom'
import { ROUTES, ROUTE_GROUPS } from '../routes'

interface RailProps {
  collapsed: boolean
  onToggle: () => void
  menuOpen?: boolean
  onClose?: () => void
  onDestinationSelect?: (path: string) => void
  currentPath?: string
}

export function Rail({ collapsed, onToggle, menuOpen = false, onClose, onDestinationSelect, currentPath }: RailProps) {
  const dialogRef = useRef<HTMLElement>(null)
  const desktopRailRef = useRef<HTMLElement>(null)
  const closeRef = useRef<HTMLButtonElement>(null)
  const groups = ROUTE_GROUPS.map((group) => ({
    ...group,
    routes: group.paths.map((path) => ROUTES.find((route) => route.path === path)).filter((route) => route !== undefined),
  }))

  useEffect(() => {
    const rail = desktopRailRef.current
    if (menuOpen) rail?.setAttribute('inert', '')
    else rail?.removeAttribute('inert')
    return () => rail?.removeAttribute('inert')
  }, [menuOpen])

  useEffect(() => {
    if (!menuOpen) return
    const previousOverflow = document.body.style.overflow
    document.body.style.overflow = 'hidden'
    closeRef.current?.focus()
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault()
        event.stopImmediatePropagation()
        onClose?.()
        return
      }
      if (event.key === 'Tab' && dialogRef.current) {
        const focusables = Array.from(dialogRef.current.querySelectorAll<HTMLElement>('a[href], button:not([disabled])'))
        const first = focusables[0]
        const last = focusables[focusables.length - 1]
        if (event.shiftKey && document.activeElement === first) {
          event.preventDefault()
          last?.focus()
        } else if (!event.shiftKey && document.activeElement === last) {
          event.preventDefault()
          first?.focus()
        }
      }
      // Native defaults (typing and link activation) remain available, while
      // document-level shell shortcuts cannot react to keys from this modal.
      event.stopImmediatePropagation()
    }
    const containFocus = (event: FocusEvent) => {
      if (dialogRef.current && !dialogRef.current.contains(event.target as Node)) closeRef.current?.focus()
    }
    // Capture first so app-level shortcuts (notably the command palette) cannot
    // run behind the modal. Tab still reaches the explicit focus trap below.
    window.addEventListener('keydown', onKeyDown, true)
    document.addEventListener('focusin', containFocus)
    return () => {
      window.removeEventListener('keydown', onKeyDown, true)
      document.removeEventListener('focusin', containFocus)
      document.body.style.overflow = previousOverflow
    }
  }, [menuOpen, onClose])

  const navigation = (
    <nav aria-label="Primary" className="min-h-0 flex-1 space-y-4 overflow-y-auto px-2 py-3">
      {groups.map(({ label, routes }) => (
        <section key={label} role="group" aria-label={label}>
          {(!collapsed || menuOpen) && <h2 className="px-3 pb-1 text-xs font-semibold tracking-wide text-muted">{label}</h2>}
          <div className="space-y-0.5">
            {routes.map(({ path, label: routeLabel, icon: Icon }) => (
              <NavLink
                key={path}
                to={path}
                end={path === '/'}
                data-rail-item=""
                title={collapsed && !menuOpen ? routeLabel : undefined}
                aria-label={collapsed && !menuOpen ? routeLabel : undefined}
                onClick={menuOpen ? (event) => {
                  if (path === currentPath) event.preventDefault()
                  onDestinationSelect?.(path)
                } : undefined}
                className={({ isActive }) => clsx(
                  'group relative flex min-h-10 items-center gap-3 rounded-lg px-3 text-sm font-medium transition-colors',
                  collapsed && !menuOpen && 'justify-center px-0',
                  isActive ? 'bg-accent/10 text-accent' : 'text-muted hover:bg-surface-2 hover:text-text',
                )}
              >
                {({ isActive }) => <>
                  {isActive && <span className="absolute bottom-2 left-0 top-2 w-0.5 rounded-full bg-accent" aria-hidden="true" />}
                  <Icon className="h-[18px] w-[18px] shrink-0" aria-hidden="true" />
                  {(!collapsed || menuOpen) && <span>{routeLabel}</span>}
                </>}
              </NavLink>
            ))}
          </div>
        </section>
      ))}
    </nav>
  )

  return <>
    <aside ref={desktopRailRef} aria-hidden={menuOpen || undefined} className={clsx('atlas-desktop-rail sticky top-0 h-screen shrink-0 flex-col border-r border-border bg-surface/90 backdrop-blur', collapsed ? 'w-[68px]' : 'w-[208px]')}>
      <div className={clsx('flex h-16 shrink-0 items-center gap-3 px-4', collapsed && 'justify-center px-0')}>
        <AtlasMark />
        {!collapsed && <div className="leading-tight"><div className="text-[15px] font-semibold tracking-tight">Atlas</div><div className="font-mono text-[10px] uppercase tracking-[0.14em] text-muted">Knowledge hub</div></div>}
      </div>
      {navigation}
      <div className="shrink-0 border-t border-border p-2">
        <button type="button" onClick={onToggle} aria-label={collapsed ? 'Expand sidebar' : 'Collapse sidebar'} className={clsx('flex min-h-10 w-full items-center gap-3 rounded-lg px-3 text-sm text-muted transition hover:bg-surface-2 hover:text-text', collapsed && 'justify-center px-0')}>
          {collapsed ? <PanelLeftOpen className="h-[18px] w-[18px]" aria-hidden="true" /> : <PanelLeftClose className="h-[18px] w-[18px]" aria-hidden="true" />}
          {!collapsed && <span>Collapse</span>}
        </button>
      </div>
    </aside>
    {menuOpen && <div className="atlas-menu-backdrop" onMouseDown={(event) => { if (event.target === event.currentTarget) onClose?.() }}>
      <aside ref={dialogRef} role="dialog" aria-modal="true" aria-label="Atlas navigation menu" className="atlas-menu-panel flex h-full w-[min(20rem,calc(100vw-2rem))] flex-col border-r border-border bg-surface shadow-lift">
        <div className="flex h-16 shrink-0 items-center justify-between border-b border-border px-4">
          <div className="flex items-center gap-3"><AtlasMark /><span className="text-sm font-semibold">Atlas menu</span></div>
          <button ref={closeRef} type="button" onClick={onClose} className="flex min-h-10 min-w-10 items-center justify-center rounded-lg text-muted hover:bg-surface-2 hover:text-text" aria-label="Close menu"><X aria-hidden="true" /></button>
        </div>
        {navigation}
      </aside>
    </div>}
  </>
}

function AtlasMark() {
  return <svg viewBox="0 0 32 32" className="h-8 w-8 shrink-0" aria-hidden="true"><rect width="32" height="32" rx="9" className="fill-accent" /><circle cx="16" cy="16" r="7" fill="none" strokeWidth="2" className="stroke-accent-fg" /><path d="M16 5v22M5 16h22" strokeWidth="1.5" opacity=".6" className="stroke-accent-fg" /></svg>
}
