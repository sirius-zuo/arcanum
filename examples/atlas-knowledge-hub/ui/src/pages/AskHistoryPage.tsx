import { Link, useParams } from 'react-router-dom'
import { PageHeader } from '../components/PageHeader'
import { TurnCard } from '../components/TurnCard'
import { listAnswers, readAnswer } from '../state/askHistory'
import { useBootstrap } from '../state/bootstrap'

const navLink = 'inline-flex min-h-9 items-center text-sm font-medium text-accent underline'

export default function AskHistoryPage() {
  const { id } = useParams()
  const { data: boot } = useBootstrap()
  if (!boot) return null

  if (id) {
    const answer = readAnswer(boot.collection, id)
    return <>
      <PageHeader title="Saved answer" actions={<Link to="/ask/history" className={navLink}>Q&amp;A History</Link>} />
      {answer ? <TurnCard key={id} meta={answer.meta} state={answer.state} />
        : <p>This answer is unavailable in this tab for the current collection.</p>}
    </>
  }

  const answers = listAnswers(boot.collection)
  return <>
    <PageHeader title="Q&A History" actions={<Link to="/ask" className={navLink}>Ask a question</Link>} />
    {answers.length === 0 ? <p>No saved answers in this tab for this collection.</p> : (
      <ul className="max-w-3xl divide-y divide-border rounded-lg border border-border bg-surface">
        {answers.map(({ id, question }) => <li key={id}>
          <Link to={`/ask/history/${id}`} className="block break-words px-4 py-3 font-medium text-accent hover:underline">{question}</Link>
        </li>)}
      </ul>
    )}
  </>
}
