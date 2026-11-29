import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { Outlet, useLocation } from 'react-router-dom'
import { Rail } from './Rail'
import { TopBar } from './TopBar'
import { ErrorState } from './ErrorState'
import { CommandPalette } from './CommandPalette'
import type { PaletteAction } from './CommandPalette'
import { TourOverlay } from './TourOverlay'
import { Inspector, InspectorProvider } from './Inspector'
import { CommandActionsProvider, useCommandActions } from '../state/commandActions'
import { TourProvider } from '../state/tour'
import { OperationsProvider } from '../state/operations'
import { IngestEventsProvider } from '../state/ingestEvents'
import { useApplyUpdate, useHealth, useLibrary, useLoadSamples } from '../api/library'
import { loadBlockedReason } from './LoadCorpusButton'
import { useTheme } from '../state/theme'
import { useBootstrap } from '../state/bootstrap'
import { safeGet, safeSet } from '../lib/storage'

const KEY = 'atlas.rail.collapsed'

function initialCollapsed(): boolean {
  const stored = safeGet(KEY)
  if (stored === '1') return true
  if (stored === '0') return false
  return false
}

/** Palette actions that need app state; routes are added by the palette itself. */
function AppCommandPalette() {
  const load = useLoadSamples()
  const update = useApplyUpdate()
  const { toggle } = useTheme()
  const { run } = useCommandActions()
  const health = useHealth().data
  const docs = useLibrary().data?.documents.length ?? 0
  // The same gates as the Overview buttons: not ready blocks both, an update needs a corpus.
  const loadBlocked = loadBlockedReason(health) ?? (load.isPending ? 'Loading' : undefined)
  const updateBlocked = !health?.ready ? 'Not ready' : docs === 0 ? 'Load the corpus first' : update.isPending ? 'Applying' : undefined
  const actions = useMemo<PaletteAction[]>(
    () => [
      { id: 'load', label: 'Load sample corpus', run: () => load.mutate(), disabledReason: loadBlocked },
      { id: 'update', label: 'Apply policy update', run: () => update.mutate(), disabledReason: updateBlocked },
      { id: 'theme', label: 'Toggle theme', run: toggle },
      { id: 'tour', label: 'Start tour', run: () => run('tour.start') },
    ],
    [load, update, toggle, run, loadBlocked, updateBlocked],
  )
  return <CommandPalette actions={actions} />
}

export function AppShell() {
  const [collapsed, setCollapsed] = useState(initialCollapsed)
  const [menuOpen, setMenuOpen] = useState(false)
  const menuTriggerRef = useRef<HTMLButtonElement>(null)
  const appSurfaceRef = useRef<HTMLDivElement>(null)
  const focusHeadingAfterMenuNav = useRef(false)
  const location = useLocation()
  const previousPath = useRef(location.pathname)
  const { error, retry } = useBootstrap()

  useEffect(() => {
    const surface = appSurfaceRef.current
    if (menuOpen) surface?.setAttribute('inert', '')
    else surface?.removeAttribute('inert')
    return () => surface?.removeAttribute('inert')
  }, [menuOpen])

  useEffect(() => {
    if (previousPath.current === location.pathname) return
    previousPath.current = location.pathname
    setMenuOpen(false)
    if (!focusHeadingAfterMenuNav.current) return
    focusHeadingAfterMenuNav.current = false
    let observer: MutationObserver | undefined
    let timeout: number | undefined
    const focusHeading = () => {
      const heading = document.querySelector<HTMLElement>('#main-content h1')
      if (!heading) return false
      if (!heading.hasAttribute('tabindex')) heading.tabIndex = -1
      heading.focus()
      observer?.disconnect()
      if (timeout) window.clearTimeout(timeout)
      return true
    }
    requestAnimationFrame(() => {
      if (focusHeading()) return
      observer = new MutationObserver(() => focusHeading())
      const main = document.querySelector('#main-content')
      if (main) observer.observe(main, { childList: true, subtree: true })
      timeout = window.setTimeout(() => observer?.disconnect(), 3000)
    })
    return () => { observer?.disconnect(); if (timeout) window.clearTimeout(timeout) }
  }, [location.pathname])

  useEffect(() => {
    if (typeof window.matchMedia !== 'function') return
    const media = window.matchMedia('(min-width: 1200px)')
    const closeOnDesktop = (event: MediaQueryListEvent | MediaQueryList) => {
      if (event.matches) setMenuOpen(false)
    }
    closeOnDesktop(media)
    media.addEventListener('change', closeOnDesktop)
    return () => media.removeEventListener('change', closeOnDesktop)
  }, [])

  const toggle = () =>
    setCollapsed((c) => {
      safeSet(KEY, c ? '0' : '1')
      return !c
    })

  const closeMenu = useCallback(() => {
    setMenuOpen(false)
    requestAnimationFrame(() => menuTriggerRef.current?.focus())
  }, [])

  const selectMenuDestination = (path: string) => {
    focusHeadingAfterMenuNav.current = true
    setMenuOpen(false)
    if (path === location.pathname) {
      requestAnimationFrame(() => {
        const heading = document.querySelector<HTMLElement>('#main-content h1')
        if (heading) { if (!heading.hasAttribute('tabindex')) heading.tabIndex = -1; heading.focus() }
        focusHeadingAfterMenuNav.current = false
      })
    }
  }

  return (
    <OperationsProvider>
    <IngestEventsProvider>
    <CommandActionsProvider>
    <TourProvider>
    <InspectorProvider>
    <div className="flex min-h-screen w-full">
      <a href="#main-content" className="atlas-skip-link" tabIndex={menuOpen ? -1 : undefined}>Skip to main content</a>
      <Rail collapsed={collapsed} onToggle={toggle} menuOpen={menuOpen} onClose={closeMenu} onDestinationSelect={selectMenuDestination} currentPath={location.pathname} />
      <div ref={appSurfaceRef} className="min-w-0 flex-1">
        <TopBar onMenu={() => setMenuOpen(true)} menuOpen={menuOpen} menuTriggerRef={menuTriggerRef} />
        <TourOverlay />
        <main id="main-content" className="mx-auto w-full max-w-[1200px] px-4 py-6 sm:px-8 sm:py-10">
          {error ? (
            <ErrorState
              title="Atlas could not reach its server"
              message={error.message}
              fix="cargo run   # in examples/atlas-knowledge-hub, then reload"
              action={
                <button
                  type="button"
                  onClick={retry}
                  className="h-8 rounded-lg border border-border bg-surface px-3 text-sm font-medium transition hover:shadow-soft"
                >
                  Try again
                </button>
              }
            />
          ) : (
            <Outlet />
          )}
        </main>
      </div>
      <Inspector />
      <AppCommandPalette />
    </div>
    </InspectorProvider>
    </TourProvider>
    </CommandActionsProvider>
    </IngestEventsProvider>
    </OperationsProvider>
  )
}
