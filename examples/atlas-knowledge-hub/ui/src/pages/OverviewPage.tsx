import {
  ArrowRight,
  ChevronDown,
  Activity,
  BookOpen,
  Boxes,
  FileSearch,
  FlaskConical,
  GitFork,
  History,
  Layers,
  LineChart,
  MessageSquareText,
  Plug,
  Scissors,
  Search,
  ShieldCheck,
} from 'lucide-react'
import type { LucideIcon } from 'lucide-react'
import { Link, useLocation } from 'react-router-dom'
import { useEffect, useRef } from 'react'
import { useTerminalCount } from '../api/ingest'
import { useHealth, useLibrary, useLoadSamples } from '../api/library'
import type { Bootstrap, DemoHealth, Library } from '../api/types'
import { CapabilityCard } from '../components/CapabilityCard'
import type { CapabilityStatus } from '../components/CapabilityCard'
import { HealthChecklist } from '../components/HealthChecklist'
import { HowItWorks } from '../components/HowItWorks'
import { LoadCorpusButton } from '../components/LoadCorpusButton'
import { useBootstrap } from '../state/bootstrap'
import { useOperations } from '../state/operations'

interface Capability {
  title: string
  description: string
  to: string
  icon: LucideIcon
  status: (ctx: StatusContext) => CapabilityStatus
}

interface StatusContext {
  boot: Bootstrap | null
  health: DemoHealth | undefined
  library: Library | undefined
}

function docCount(ctx: StatusContext): number {
  return ctx.library?.documents.length ?? 0
}

function featureStatus(on: boolean | undefined, label: string): CapabilityStatus {
  if (on === undefined) return { label: 'Checking' }
  return on ? { label, tone: 'supported' } : { label: 'Disabled', tone: 'noclaim' }
}

const loaded = (ctx: StatusContext, fallback: string): CapabilityStatus =>
  docCount(ctx) > 0 ? { label: `${docCount(ctx)} documents`, tone: 'accent', mono: true } : { label: fallback }

/** One card per row of the capability matrix (spec 9), grouped by the page that shows it. */
const CAPABILITIES: Capability[] = [
  { title: 'Durable ingestion', description: 'Idempotent operations through the full pipeline, with live progress events.', to: '/library', icon: BookOpen, status: (c) => loaded(c, 'Load the corpus') },
  { title: 'Versions and deletion', description: 'Every re-ingest is a new version; the old one is superseded. Sources can be deleted.', to: '/library', icon: History, status: (c) => {
      const versions = c.library?.documents.reduce((n, d) => n + d.versions.length, 0) ?? 0
      return versions > docCount(c) ? { label: 'Superseded versions', tone: 'partial' } : { label: 'Apply the update' }
    } },
  { title: 'Chunking and preprocessing', description: 'Per-backend chunkers; compare strategies side by side on a real document.', to: '/lab', icon: Scissors, status: () => ({ label: 'Inspect chunks' }) },
  { title: 'Multi-strategy retrieval', description: 'Vector, BM25, graph and RAPTOR retrieval fused by reciprocal rank, with the winner shown.', to: '/search', icon: Search, status: (c) => ({ label: c.boot ? `Mode: ${c.boot.orchestration_mode}` : 'Checking', mono: true, tone: 'accent' }) },
  { title: 'Context packing', description: 'Token-budgeted, numbered passages rendered as XML, Markdown or a list.', to: '/context', icon: Layers, status: (c) => featureStatus(c.boot?.features.context, 'Enabled') },
  { title: 'Grounded generation', description: 'Streaming answers with clickable citations back to the passages.', to: '/ask', icon: MessageSquareText, status: (c) => {
      const g = c.boot?.generators.find((x) => x.is_default)
      return c.boot?.features.generate ? { label: g ? g.model : 'Enabled', tone: 'supported', mono: true } : featureStatus(c.boot?.features.generate, 'Enabled')
    } },
  { title: 'Verification', description: 'Sentence-level verdicts from a judge, with strict citation checking.', to: '/verify', icon: ShieldCheck, status: (c) => (c.boot?.features.verify ? { label: c.boot.judge ? `Judge: ${c.boot.judge}` : 'No judge', tone: c.boot.judge ? 'supported' : 'partial', mono: true } : featureStatus(c.boot?.features.verify, 'Enabled')) },
  { title: 'Evidence and provenance', description: 'Trace any id to the exact bytes of the source version it came from.', to: '/evidence', icon: FileSearch, status: (c) => featureStatus(c.boot?.features.evidence, 'Enabled') },
  { title: 'Knowledge graph', description: 'Entities and relations extracted from the corpus, each linked to evidence.', to: '/graph', icon: GitFork, status: (c) => loaded(c, 'Fills after load') },
  { title: 'Chunk experiments', description: 'Benchmark chunking strategies and run shadow experiments with the sample-size caveat.', to: '/lab', icon: FlaskConical, status: (c) => featureStatus(c.boot?.features.experiments, 'Enabled') },
  { title: 'Retrieval evaluation', description: 'Hit rate, MRR and NDCG against a golden set of twelve questions.', to: '/lab', icon: LineChart, status: (c) => loaded(c, 'Needs a corpus') },
  { title: 'Auth, roles and audit', description: 'Scoped API keys, key rotation and an audit log of every call. Retention GC is explained.', to: '/admin', icon: Boxes, status: (c) => (c.boot?.features.gc ? { label: 'GC available', tone: 'supported' } : { label: 'GC needs Postgres', tone: 'noclaim' }) },
  { title: 'Observability', description: 'Metrics, circuit breakers, readiness and a live event feed.', to: '/admin', icon: Activity, status: (c) => (c.health ? (c.health.ready ? { label: 'Ready', tone: 'supported' } : { label: 'Needs attention', tone: 'unsupported' }) : { label: 'Checking' }) },
  { title: 'MCP server', description: 'Seven tools for any MCP client, with copyable config and curl snippets.', to: '/connect', icon: Plug, status: (c) => ({ label: c.boot ? `Port ${c.boot.mcp_port}` : 'Checking', mono: true, tone: 'accent' }) },
]

const HOW_ARCANUM = [
  'POST /api/v1/ingestion-operations (the same durable pipeline the load button drives)',
]
const HOW_DEMO = [
  'GET /demo/bootstrap',
  'GET /demo/health',
  'GET /demo/samples',
  'GET /demo/library',
  'POST /demo/samples/load',
]

const primary = 'inline-flex min-h-10 items-center gap-2 rounded-lg bg-accent px-4 py-2 text-sm font-semibold text-accent-fg hover:opacity-90'
const secondary = 'inline-flex min-h-10 items-center gap-2 rounded-lg border border-border px-4 py-2 text-sm font-medium hover:bg-surface-2'

export default function OverviewPage() {
  const { data: boot } = useBootstrap()
  const health = useHealth()
  const library = useLibrary()
  const load = useLoadSamples()
  const { ops } = useOperations()
  const progress = useTerminalCount(ops.map((o) => o.operation_id))
  const location = useLocation()
  const healthDetails = useRef<HTMLDetailsElement>(null)
  const requestedHealth = location.state?.focusHealth === true
  useEffect(() => {
    if (requestedHealth && healthDetails.current) {
      healthDetails.current.open = true
      healthDetails.current.querySelector('summary')?.focus()
    }
  }, [location.key, requestedHealth])
  const ctx: StatusContext = { boot, health: health.data, library: library.data }
  const count = library.data?.documents.length
  const stale = library.isError || health.isError

  function collectionAction() {
    if (stale) {
      const failing = library.isError ? library : health
      return <div role="alert" className="space-y-2 text-sm">
        <p className="font-medium">{library.isError ? 'Collection could not be read' : 'Health could not be read'}</p>
        <p className="break-words text-muted">{failing.error?.message}</p>
        <button type="button" className={secondary} onClick={() => void failing.refetch()}>
          {library.isError ? 'Retry collection' : 'Retry health check'}
        </button>
      </div>
    }
    if (health.data && !health.data.ready) {
      return <p role="status" className="text-sm text-vink-partial">
        {health.data.checks.find((check) => !check.ok)?.label ?? 'Atlas is not ready'}. See the health checks below.
      </p>
    }
    if (!health.data || count === undefined) return <p role="status" className="text-sm text-muted">Checking collection…</p>
    if (load.isPending || progress.done < progress.total) {
      return <div className="flex flex-wrap items-center gap-3">
        <Link to="/library" className={primary}>View ingestion <ArrowRight size={16} aria-hidden="true" /></Link>
        <p role="status" className="text-sm text-muted">
          {progress.total ? `${progress.done}/${progress.total} operations finished` : 'Submitting documents…'}
        </p>
      </div>
    }
    if (count === 0) {
      return <LoadCorpusButton health={health.data} loading={load.isPending} trackedCount={0} onLoad={() => load.mutate()} />
    }
    return <div className="space-y-2">
      {!boot?.features.generate && <p className="text-sm text-muted">Generation is unavailable for this collection.</p>}
      <div className="flex flex-wrap gap-2">
        {boot?.features.generate && <Link to="/ask" state={{ focusQuestion: true }} className={primary}>
          Ask a question <ArrowRight size={16} aria-hidden="true" />
        </Link>}
        <Link to="/search" className={boot?.features.generate ? secondary : primary}><Search size={16} aria-hidden="true" />Search documents</Link>
      </div>
    </div>
  }

  return (
    <div className="mx-auto max-w-5xl space-y-6">
      <header className="flex flex-wrap items-center justify-between gap-3">
        <h1 className="text-[28px] font-semibold tracking-tight">Overview</h1>
        <HowItWorks arcanum={HOW_ARCANUM} demo={HOW_DEMO} />
      </header>
      <section aria-labelledby="collection-title" className="rounded-card border border-border bg-surface p-5 shadow-soft sm:p-8">
        <div className="mb-6 flex flex-wrap items-start justify-between gap-4">
          <div className="min-w-0">
            <p className="mb-1 text-sm text-muted">Collection</p>
            <h2 id="collection-title" className="break-words text-2xl font-semibold tracking-tight">{boot?.collection ?? library.data?.collection ?? 'Loading…'}</h2>
            {count !== undefined && <p className="mt-1 text-sm text-muted">{count} {count === 1 ? 'document' : 'documents'}{library.isError && ' · last known count'}</p>}
          </div>
          <Link to="/library" className={secondary}><BookOpen size={16} aria-hidden="true" />Library</Link>
        </div>
        {collectionAction()}
        {load.isError && <p role="alert" className="mt-3 text-sm text-vink-unsupported">{load.error.message}</p>}
      </section>
      <details ref={healthDetails} open={health.data && !health.data.ready || requestedHealth}
        className="group scroll-mt-24 rounded-card border border-border bg-surface">
        <summary className="flex min-h-14 cursor-pointer list-none flex-wrap items-center gap-3 px-5 py-3">
          <Activity size={18} aria-hidden="true" className="text-muted" />
          <span className="font-semibold">System health</span>
          <span className="ml-auto text-sm text-muted">{health.isError ? 'Unavailable' : health.data?.ready ? 'Ready' : health.data ? 'Needs attention' : 'Checking…'}</span>
          <ChevronDown size={16} aria-hidden="true" className="text-muted group-open:rotate-180" />
        </summary>
        <div className="border-t border-border px-5 py-2">
          {health.data ? <HealthChecklist checks={health.data.checks} /> : <p className="py-2 text-sm text-muted">{health.isError ? health.error.message : 'Checking service readiness…'}</p>}
        </div>
      </details>
      <details className="group border-t border-border pt-2">
        <summary className="flex min-h-12 cursor-pointer list-none items-center gap-2 font-semibold">
          Explore capabilities <ChevronDown size={16} aria-hidden="true" className="text-muted group-open:rotate-180" />
        </summary>
        <div className="grid gap-4 pt-2 sm:grid-cols-2 xl:grid-cols-3">
          {CAPABILITIES.map((c) => <CapabilityCard key={c.title} title={c.title} description={c.description}
            to={c.to} icon={c.icon} status={c.status(ctx)} />)}
        </div>
      </details>
    </div>
  )
}
