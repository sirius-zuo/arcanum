# Atlas Knowledge Hub for professional use

Design recommendation · 29 November 2026 · Baseline `6c58f4d`

## Principles for professional users

| Principle | What it means for Atlas | Basis |
| --- | --- | --- |
| Put the current job first. | A reader with documents already loaded should immediately see how to ask a question. A first-time operator with an empty collection needs setup. | [Nielsen Norman Group, usability heuristics](https://www.nngroup.com/articles/ten-usability-heuristics/) |
| Keep expert tools discoverable. | Give frequent destinations stable names and positions. Group specialist tools, retain direct links and keyboard shortcuts, and keep the command palette searchable by familiar names. | [IBM Carbon, left navigation](https://carbondesignsystem.com/components/UI-shell-left-panel/usage/) and [NN/g](https://www.nngroup.com/articles/ten-usability-heuristics/) |
| Expose the basis for a decision where it is made. | From a claim, show its exact passage, document and version. A generated answer, a cited answer and a checked answer communicate different facts. | [Microsoft HAX, local explanations](https://www.microsoft.com/en-us/haxtoolkit/pattern/g11-a-local-explanations/) and [Liu et al., evaluating verifiability](https://aclanthology.org/2023.findings-emnlp.467/) |
| Give failure states a next action. | Distinguish an empty collection, an unavailable service, missing evidence and an interrupted answer. Keep the question or partial answer available during recovery. | [NN/g, error recovery](https://www.nngroup.com/articles/ten-usability-heuristics/) and [Microsoft’s human–AI interaction research](https://www.microsoft.com/en-us/research/publication/guidelines-for-human-ai-interaction/) |
| Design for sustained reading and keyboard use. | Give the answer a comfortable line length. Keep focus visible, move it deliberately when opening a source, and return it to the same citation. Text labels carry every verdict. | [W3C WCAG 2.2](https://www.w3.org/TR/WCAG22/) and [WAI dialog interaction guidance](https://www.w3.org/WAI/ARIA/apg/patterns/dialog-modal/) |

The verifiability study assessed both whether statements had supporting citations and whether each citation actually supported its associated statement. That distinction determines an important copy decision here. “Cited passage” describes a link. “Verification passed” requires a completed verification result. A historical answer can pass that check and still cite a superseded policy. The studies motivate the design. They do not measure Atlas users.

## Where the current interface costs effort

Arcanum ships seven example applications. Atlas is its [all-capabilities showcase](../../../examples/atlas-knowledge-hub/README.md), and its tour asks readers to generate an answer, verify it and trace a claim to source text. I chose Atlas as the design target. The primary scenario is a professional finding an answer they can defend to a colleague. A secondary scenario is an operator checking the collection or investigating a retrieval result. These are working assumptions derived from the product and its tour. Frequency and satisfaction remain unmeasured.

I inspected the shipped React interface in Chromium using a synthetic ready collection containing one document, and separately observed its real bootstrap-error screen with the backend offline. I traced the answer and verification paths through the components and the security-policy sample.

| Current observation | Consequence inferred from the walkthrough | Priority |
| --- | --- | --- |
| With a document already present, Overview still leads with “Load sample corpus”, a tour and a policy update. Health and 14 capability links follow. | The page gives setup priority even when the reader can start working. The primary Ask link lives in the rail alongside ten peers. | First |
| At 1366 × 768 and 1024 × 768 the empty Ask textarea began at y=533. The heading and empty-state panel both explain Ask. Four example questions, model controls and judge guidance surround the composer. | A large share of the first screen describes an action before offering it. | First |
| TurnCard gives the generation outcome an “ok” chip and token statistics above verification. VerificationSlot repeats the answer with selectable sentences when a result arrives. PassagePanel shows strategy badges before the text and source version. | A successful run can look like a positive judgment. Readers must reconcile two renderings of an answer while locating its source. | First |
| On fresh load at 1024 px the navigation rail uses 68 px and icon-only labels. At 390 px, Ask occupied 471 px of document width and its textarea measured 232 px. | Icons add recall burden on laptops. Narrow windows and zoom reduce usable reading space. The previous spec targeted 1024 px and above. | Address in the shared shell and the redesigned path |
| Existing citation buttons resolve within a turn. SourceViewer already highlights UTF-8 byte ranges. The app has a searchable palette, tour, visible stop control and distinct verification errors. | Reuse those behaviors. The opportunity is to change when and where readers encounter them. | Preserve |

Code anchors for the audit are [Overview](../../../examples/atlas-knowledge-hub/ui/src/pages/OverviewPage.tsx), [shell](../../../examples/atlas-knowledge-hub/ui/src/components/AppShell.tsx), [Ask](../../../examples/atlas-knowledge-hub/ui/src/pages/AskPage.tsx), [answer turn](../../../examples/atlas-knowledge-hub/ui/src/components/TurnCard.tsx) and [verification](../../../examples/atlas-knowledge-hub/ui/src/components/VerificationSlot.tsx).

## Design decision

Choose a collection-aware Overview and a focused Ask workspace. Overview answers “What can I do with this collection now?” Ask answers “What does the collection say, and which version supports that statement?” The latter should fit on one reading surface until a user requests more detail.

| Approach considered | Trade-off |
| --- | --- |
| Visual refresh of the current dashboard | Cheap to implement. The seeded page would still emphasize setup, and generation statistics would still precede the verification result. |
| Open every session directly in Ask | Shortest path for returning readers. Empty, unavailable and operator sessions would lose their useful landing context. |
| **Collection-aware Overview + focused Ask** | Adds one explicit navigation action for a returning reader. Preserves setup, the tour, direct routes and a clear path for inspecting a claim. |

## Interaction specification

### 1. Navigation and reading area

Use the existing Atlas mark, indigo action color, zinc surfaces and light/dark theme tokens. Keep Inter for reading and JetBrains Mono for IDs, byte ranges and diagnostics. Use a 16 px answer with 1.6 line height, a 60–72 character reading measure where space permits, and 14 px secondary labels. Use spacing and headings to separate question, answer and evidence. Reserve tinted status surfaces for information that affects interpretation.

Use labeled groups in this order. Workspace contains Overview, Ask, Search and Library. Analysis contains Context, Verify, Evidence, Graph and Lab. Operations contains Admin and Connect. On expanded desktop navigation all groups start open. Keep every current path, route label, palette action and tour deep link. Grouping is a presentation over the route registry. It must not change tour order. Remove decorative step numbers from page headers outside the actual guided tour.

At 1200 px and above use a labeled 208 px sidebar, with the existing user-controlled collapse preference. From 768–1199 px use compact navigation with a visible “Menu” button for labeled destinations. Below 768 px give the reading area the full width and use that same labeled menu. Closing the menu returns focus to its trigger, choosing a destination moves focus to the route heading. Keep the menu modal while open and support Escape, Tab containment and browser zoom. Keep collection, health, tour and theme available. Wrap or group utility controls on narrow screens. Add a skip link to main. Content gutters are 32 px wide and 16 px on narrow screens.

### 2. Overview chooses its primary action from known state

The page heading is “Overview”. Show collection name, confirmed document count and one primary action. Keep Search and Library reachable directly. Put the existing 14 linked capability entries in a collapsed “Explore capabilities” disclosure, retain live status when expanded, and provide the tour from the header. Put sample updates with the Library’s existing update action. Retain the health checklist and its copyable recovery hints.

| First matching state | Main action or feedback |
| --- | --- |
| Bootstrap unavailable | Show the existing connection error, recovery command and “Try again”. Header health reads “Server unavailable”. |
| Health/library request failed, or health reports a failed check | Name the failing request with a retry, or show the failing readiness check and its fix. Keep the health link pointed at the visible checklist. |
| Reading initial health or library | “Checking collection…” with a status announcement. An unknown count must never trigger an empty-library prompt. |
| A load was requested and its mutation is pending, or tracked operations are still unresolved | Show “View ingestion” linking to Library and the known terminal/total count. A terminal count describes finished operations, including failures. Library owns per-operation success/failure. |
| Ready, zero documents | “Load sample corpus” calls the existing mutation once. Surface any submission error with a retry. Re-evaluate from confirmed library data after ingestion. |
| Ready, one or more documents, generation available | “Ask a question” opens /ask and focuses the question. “Search documents” is secondary. |
| Ready with documents, generation unavailable | “Search documents” opens /search. State that generation is unavailable. |

A stale response can be displayed as last-known data with a refresh error. When authoritative state is unknown, avoid issuing automatic loads or claiming readiness. Keep the working collection accessible by direct navigation.

### 3. Asking and reading

On the first Ask screen put the visible “Question” label, multiline field and primary submit control directly below the heading. Keep the first editable field and submit in the initial 1024 × 768 viewport. Show “Verify answer” and its availability next to submit. Place answer/summarize mode and generator in “Answer settings” with a compact summary of non-default choices. Offer examples under “Example questions”. Preserve the mode-specific submit label, Cmd/Ctrl+Enter, plain Enter for a newline, Stop while streaming, error draft recovery, and the existing prefill from other pages. With generation disabled, offer an actual link to Search.

Ask shows one question and answer at a time. Submitting a question replaces the displayed Q&A and starts an independent request. Show the submitted question first, followed by its answer as it streams. During a run keep the composer and Stop reachable without covering focused evidence or the last line of text. Use normal flow at short heights/narrow widths.

Place a visible “Q&A History” link beside the Ask heading, including before the first submission. The link opens a separate view listing earlier questions. Selecting a question reopens its original answer with its citations and recorded verification status and results. Reopening reads the saved answer without rerunning generation or verification. Each citation opens the passage and document version used for that answer, even when a newer answer uses the same citation label.

Announce stage changes once. Use “Retrieving passages”, “Generating answer”, then “Checking sentences” only when appropriate. Never announce every token. On completion put verification status immediately after the answer. “Verification was off”, “Verification passed”, “Verification failed to run” and a completed check reporting unsupported claims are distinct states. Display the server’s verdict, counts and strict-citation setting. Put the existing second annotated rendering with selectable sentences under “Sentence checks”, expanded by default on a failed verdict. Keep partial, stopped, truncated, no-context, unknown-reference and lost-verification notices visible. Raw outcome, token usage, timing and model identifiers belong in “Run details”.

### 4. Following a source

Activating P1 opens the exact cited passage for that turn. Show the passage ID, source filename or URI, version and excerpt first. Use the verified evidence quote and its matched range only when the server supplies them. With passage-only data, label it “Cited passage”. Keep all retrieved passages available under “All passages”, including uncited ones. Place strategy badges and byte offsets in “Source details”. Load canonical text using the existing document ID and version. Display its actual version status when available. A missing snapshot still allows reading the retrieved excerpt, with “Version status unavailable” if necessary. Never silently replace v1 with the latest version.

Put the answer beside its selected source only when the **available turn width** is at least 900 px. Below that, put the source immediately after the answer in document order. Keep one source region per turn, with a stable selection until it is closed or another citation in that turn is activated. Enter or Space opens it. Move focus to its heading on explicit selection, and Close or Escape from the pane returns focus to the initiating citation. A repeated P1 in another turn resolves against that turn’s context. Unknown references expose their explanation and have no source-opening action. Honor reduced motion. Use the existing byte-offset conversion for non-ASCII text.

The shell, Overview and this review flow should reflow at 320 CSS px. Normal text should meet 4.5:1 contrast, component boundaries needed to identify a control and focus indicators 3:1 against adjacent colors, and interactive targets should meet the WCAG 2.2 AA minimum of 24 × 24 CSS px or its spacing exception. Keep visible labels for verdict and version status in both themes. Specialist graphs and data tables keep their own scrolling regions. [WCAG 2.2](https://www.w3.org/TR/WCAG22/)

## Design review

[Open the interactive study](../../design/atlas-answer-review.html). Select “Verify answer”, run the fixed policy question and open P1. The study isolates the Ask content area. The navigation, live engine and streaming behavior are specified above. The policy excerpt is copied from the [version 1 fixture](../../../examples/atlas-knowledge-hub/samples/security-policy.md). Its byte range is [583, 653). The [version 2 fixture](../../../examples/atlas-knowledge-hub/samples/updates/security-policy.md) changes the interval to 180 days.

| Task reviewed | Evidence | Judgment |
| --- | --- | --- |
| Start work in a populated collection | The baseline fixture showed Load first. The Overview state table gives a populated, ready collection one explicit path to Ask, while an empty collection still has a setup action. | The decision hierarchy improves on paper. Validate which first action professionals actually choose. |
| Determine whether a claim was checked | The prototype showed “Verification was off” on an unchecked run and “Verification passed · 1 supported sentence” on the checked fixture. | The two outcomes are distinguishable without opening diagnostics. Real stream ordering still needs integration coverage. |
| Decide whether a historical answer applies today | In Chromium at 1366 × 768 the answer and source appeared side by side. One citation activation showed the 90-day wording and the “Superseded” label together. | A reader has the information to distinguish historical support from current applicability. Actual interpretation needs a participant task. |
| Read a citation in a narrow window and return to the claim | The source stacked at 390 and 320 CSS px. Document widths were exactly 390 and 320. Opening focused the source heading. Escape closed it and returned focus to P1. | The isolated layout and focus path work. The production shell, assistive technology and long answers remain implementation checks. |

**Verdict.** Proceed with the collection-aware entry and citation-reading flow. The clearest demonstrated improvement is that a reader can inspect the actual wording and see that the policy is superseded in the same view. The main trade-off is an extra disclosure for engineers inspecting timings, model settings or retrieved passages. Keep those labels stable and preserve the dedicated specialist routes. No professional-user sessions were conducted. The [execution plan](../plans/2026-11-29-atlas-professional-ux.md) gives a paired task study for measuring speed, comprehension and comfort after implementation.

## Review of the implemented workspace

![The implemented Atlas Ask screen shows a supported historical answer beside its superseded source.](../../design/atlas-workspace-desktop.png)

The screenshot shows the React application with a deterministic historical-policy fixture. The green verdict describes support for the answer under that version. The amber version label tells the reader that a later policy exists.

| Original design objective | Evidence from the implementation |
| --- | --- |
| Start the appropriate task from Overview | Populated Overview opened Ask and focused Question. Component tests exercised empty, pending, failed and generation-unavailable paths. The capability catalog remained available on demand. |
| Make the first question easy to reach | At 1024 × 768, the question began 232 px from the top, up from 533 px at baseline. The submit control ended at 388 px. Both were visible together. |
| Inspect evidence and keep the reading position | Across two fixture turns with a P1 citation, opening each source showed the cited version. Escape returned focus to the invoking P1 in each turn. A separate regression test covered reopening v1 after its status changed from Active to Superseded. The source still highlighted the same canonical text. |
| Read the answer and source in a narrow window | At 1366 and 1024 CSS px the answer and source fit side by side. At 390 and 320 they stacked and page width equaled viewport width. An independent reviewer found a long filename widened the expanded passage list to 528 px. After repair, the reviewer confirmed a 320 px document with a 67-character filename and a 140-character unbroken excerpt token. |
| Keep navigation usable with a keyboard and assistive technology | All 11 route headings loaded. The command palette opened and the tour’s Ask step reached /ask. The mobile menu exposed its three named groups and destination links to a virtual screen reader. Escape returned focus to Menu. Chromium also honored reduced motion and 2× visual magnification. |
| Preserve legibility in both themes | Normal and secondary text against the main surface measured 17.72:1 and 5.85:1 in light mode, and 16.12:1 and 6.91:1 in dark mode. The accent against the same surface measured 6.29:1 and 5.94:1 respectively. These measurements cover the sampled colors. |
| Distinguish a generated answer from a checked answer | A disposable local Atlas collection ingested the supplied policy. The local generator answered “every 90 days” and P1 opened the matching canonical passage in active v1. The local judge returned invalid output. The answer and evidence remained available. The historical fixture independently exercised a completed verification and a superseded source. |

**Assessment.** The redesign removes a measurable obstacle to starting a question and makes the supporting wording and version visible in one action. Opening technical details takes an extra action, which the stable disclosure labels and dedicated analysis routes accommodate. These are observed changes in the interface. Professional users’ speed, interpretation accuracy and comfort still need the paired study in the execution plan. Assistive-technology evidence here comes from a virtual screen reader and keyboard inspection. A native screen-reader user session remains unmeasured.
