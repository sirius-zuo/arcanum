# Atlas professional workspace implementation plan

**Goal** · Help a professional start the right task for the loaded collection, read a grounded answer and inspect the exact version supporting a claim.

**Spec** · [Design, research and review](../specs/2026-11-29-atlas-professional-ux-design.md) · [Interactive answer study](../../design/atlas-answer-review.html)

**Architecture** · Use the existing Atlas React 18 application, React Router, TanStack Query, Tailwind tokens and browser-side SSE state. Derive landing actions from existing queries. Keep citation selection local to the answer turn. Use the existing version-specific canonical-text query. All paths below are relative to `examples/atlas-knowledge-hub/ui/` unless stated otherwise.

**Delivery sequence** · Start from a dedicated new branch at the implementation baseline. Deliver the shell, entry experience, question form and evidence flow in that order. Review the combined change once. Use the existing frontend tests for unchanged behavior. The Rust engine, HTTP schemas and six other examples are outside this plan.

## Global constraints

- Keep all 11 routes, Cmd/Ctrl+K, route prefills, the nine-step tour, operation tracking, both themes and current data contracts functional. Render the data returned by the configured server.
- A generation outcome, a verification verdict and a document version status describe separate facts. Preserve unknown and unavailable states.
- Restrict narrow-screen work to the shared shell, Overview and Ask review path. Use available turn width for source placement and 320 CSS px as the reflow target in this path.
- The HTML study contains one fixed historical example. The application must render arbitrary real questions, source names, versions and server outcomes.

## Review focus

Five failure modes guide the implementation checks below: a request failure mistaken for zero documents (task 2), a failed terminal operation treated as successful ingestion (task 2), a delayed verification result mistaken for a pass (task 4), the same P1 resolved against a different turn (task 4), and a missing historical snapshot substituted with the current version (task 4).

### 1. Establish the shell and navigation

- [ ] In `src/routes.ts`, represent the Workspace, Analysis and Operations groupings as ordered lists of existing paths. Have `src/components/Rail.tsx` render those groups while the existing route registry continues to supply labels, icons, palette entries and tour lookup. Remove the route-sequence eyebrow from ordinary page headers. Keep route titles and meaningful standalone context, and retain the actual tour step indicator.
- [ ] In `src/components/AppShell.tsx`, `Rail.tsx`, `TopBar.tsx` and `src/index.css`, implement the breakpoints, 208 px desktop rail, responsive gutters and skip link. Keep the desktop preference independent of the narrow menu’s open state. Implement the narrow menu as a labeled modal with a visible close control. Navigating closes it and focuses the destination heading. Escape closes it and returns focus to Menu. Keep health, tour, theme and palette operable. Utility controls must wrap before they push the page wider.
- [ ] Extend `src/components/Rail.test.tsx` and `AppShell.test.tsx` for one link per path, existing palette access, active item, keyboard escape/return and route-heading focus. Inspect the shell at 1366, 1024 and 320 CSS px. Expected result: all links remain reachable with names, and tab focus stays visible.
- [ ] Retain Inter, JetBrains Mono and the existing semantic theme tokens. Set the reading width, body line height, focus styles, reduced-motion handling and target sizes from the spec in the touched components. Verify both theme variants.

### 2. Make Overview reflect the collection

- [ ] Add a focused case table in a new `src/pages/OverviewPage.test.tsx`. Cover bootstrap failure at the shell, initial loading, request error, failed readiness, tracked ingestion, confirmed empty, seeded, and generator-disabled. Reuse existing bootstrap/query fixtures. With one document and generation enabled the primary link must be “Ask a question”. An undefined or failed library result must never expose an empty-state load action.
- [ ] In `src/pages/OverviewPage.tsx`, compose those states from `useBootstrap`, `useHealth`, `useLibrary`, `useLoadSamples`, `useOperations` and `useTerminalCount`. Show errors ahead of waiting placeholders when either initial query failed. Retry only the failed query. Use the existing load mutation and honor pending/operation state across renders. Distinguish unknown operation status from confirmed completion and provide a Library link. Check that a terminal failure with zero library documents does not transition to a populated state.
- [ ] Replace the hero with collection facts and the primary action. Keep the live capability descriptions intact in “Explore capabilities”. Link the health pill in `src/components/HealthPill.tsx` to the checklist on Overview and open/focus it on activation. On bootstrap error, label the connection failure consistently with the shell. Keep the existing Library sample-update entry and palette actions.
- [ ] Exercise an empty → loading → populated fixture and a repeated activation during the pending mutation. Expect one submitted load, progress leading to Library, and the final primary action derived from confirmed library data. Exercise a ready collection without a generator and follow its Search link.

### 3. Put the question first

- [ ] In `src/pages/AskPage.tsx` and `src/components/AskForm.tsx`, render the empty composer beneath the page heading. Retain a single form instance across first submission, or explicitly preserve mode, generator, verify and unsent input when placing it after the active turn. Put options and examples in named native disclosures. Keep the verification checkbox, unavailable reason and Ask/Stop controls outside. Focus the question on the Overview handoff only, after bootstrap resolves. Keep direct entry and the existing session-storage prefill working.
- [ ] Remove duplicate introductory copy. Preserve failed-question restore when the input is empty, honor a newer draft when present, and keep a real Search link on the unavailable-generation screen. Keep submit semantics and current request payloads. Use normal flow when a sticky composer would obscure focused answer content.
- [ ] Extend `src/components/AskForm.test.tsx` and add focused routing coverage for `AskPage`. Assert visibility of the question, availability/disabled reason, settings persistence, Ctrl/Cmd+Enter, plain Enter, Stop, and restored text. Use existing coverage where it already checks these cases. At 1024 × 768 confirm the initial field and submit are visible together without scrolling.

### 4. Make a claim traceable without losing the answer

- [ ] In `src/components/TurnCard.tsx` and `VerificationSlot.tsx`, place verification feedback directly after the answer and warnings. Keep the unannotated answer with active citations. Put the second annotated rendering and existing claim inspection under “Sentence checks”, initially open for a failed verdict. Use `OverallVerdict.tsx` and `SentenceList.tsx` for the server outcome and keyboard-selectable sentences. Move model, timing, token and judge-call statistics under “Run details”. Keep supported/unsupported counts, strictness, unmatched quotes and source-unavailable messages discoverable beside the relevant result.
- [ ] Use the existing `useAsk` phases, done outcome, requested flag, nullable verification, stop reason and error to derive the exact state copy in the spec. Preserve the no-context, partial-answer and unknown-reference notices. Verify a requested check with no result, a later successful check, a failed verdict and a judge error. Announce transitions, preserve the visible answer, and never mark a successful generation as verified.
- [ ] In `AnswerStream.tsx`, `CitationChip.tsx`, `TurnCard.tsx` and `PassagePanel.tsx` (all in `src/components/`), capture the exact activated citation element and look up `ref_id` only in the owning turn. Open a labeled, nonmodal source region for that passage. Focus its heading after mounting. Restore the initiating control on Close or Escape within the pane. Switching refs replaces the selection in that turn. Keep all retrieved passages accessible through a disclosure.
- [ ] Present excerpt, source name and version first. Reuse `useDocumentText(documentId, versionNum)` and `SourceViewer.tsx` with the cited range for canonical expansion. Use the returned version status when available. Reuse `EvidenceView.tsx` for actual quote-match flags and sentence evidence. Preserve the retrieved excerpt when canonical fetch fails. A 404 for v1 must never cause a v2 fetch. Keep raw offsets, chunk identity and retrieval strategies under source details when present. Use a container query at 900 px on the answer turn for side-by-side layout. At smaller widths insert the same pane directly below the answer.
- [ ] Extend `TurnCard.test.tsx`, `CitationChip.test.tsx`, `SourceViewer.test.tsx` and existing verification tests only where coverage is missing. Exercise two turns that both cite P1, two P1 controls in one answer, a missing/unknown reference, absent canonical text, UTF-8 offsets and superseded/unknown statuses. Verify focus returns to the actual initiating control, including when the same passage is selected from a later sentence.

### 5. Consolidated verification and independent sign-off

- [ ] Collect the four slices before review. From the UI directory, run `npm test` once for the Atlas suite and `npm run build` once for TypeScript and the production bundle. The package has no lint script. Use `git diff --check` for whitespace issues. Earlier targeted runs may use, for example, `npm test -- src/components/TurnCard.test.tsx`. A backend test run is warranted only if the implementation unexpectedly changes backend code and that scope is authorized.
- [ ] Use the same policy fixture in both versions and both themes. At 1366 × 768 and 1024 × 768, navigate from populated Overview to Ask, submit a question, open a citation, inspect the version, return focus, then repeat using a later turn. At 390 and 320 CSS px check horizontal overflow, control visibility, reading order and keyboard navigation. Check zoom/reduced motion, contrast, and the menu with a screen reader. Check the three navigation groups, all existing URLs, palette and tour links for route regressions.
- [ ] With a local Atlas backend and a disposable sample collection, follow one real answer through generation, verification, passage selection and canonical text retrieval. Use deterministic UI fixtures for errors and superseded results that are hard to reproduce live. Record which evidence came from the browser fixture and which came from the engine. The mockup verifies layout only.
- [ ] Gather findings against the design requirements, batch repairs, and rerun only the failing checks and their directly affected paths. Have an independent reviewer sign off once against the original objectives with the evidence for each. Reverting the scoped UI changes restores the previous experience without data migration.

## Measuring professional comfort after implementation

This is a proposed evaluation, separate from design-document delivery. Recruit six representative readers/reviewers and operators as an initial qualitative sample. Split the starting order between current Atlas and the redesign. Give matched, different questions on a seeded Halcyon collection to reduce learning effects. Keep corpus, viewport and answer latency equivalent. Avoid a tour before testing discoverability.

| Task given to the participant | Record |
| --- | --- |
| “You already have documents. Find the password rotation interval in the earlier policy.” | First action, time to submit, navigation errors and whether setup is triggered unnecessarily. |
| “Show the wording that supports your answer. Would you apply it today?” | Time to the correct excerpt, correct document/version, and recognition that a supported claim can cite a superseded version. |
| “Was this second answer checked? Show how you know.” Alternate off, completed fail and unavailable. | Correct interpretation without prompting, mistaken trust, and whether the user loses the answer while inspecting it. |
| “The collection is empty. Prepare it for a colleague. Then find the generation settings.” | Successful setup, repeated load attempts, expert control discovery and any loss caused by hiding settings. |

Collect a 1–7 ease rating after each task and ask what made the hardest step difficult. Compare within-person completion, errors, median time and ease in each condition. Favor the redesign if readers locate and interpret sources more reliably and report easier use, without repeated failures in setup or expert control discovery. Inspect individual mistakes alongside medians. The small study gives directional evidence. Record observed outcomes before making a claim about professional comfort.
