# Product

## Register

product

## Users

Developers who run coding agents (omp today, ACP agents later) on their own machine, an SSH host or their own cloud sandbox, and who have to review, verify and land what those agents produce. They work at a desk in long sessions, juggle several agent sessions at once, step away while a run works and come back to a "needs you" moment. They are keyboard-first, technically literate and cost-conscious, and they bring their own models, keys and machines.

## Product Purpose

C-Harness is a free, open-source native desktop client (Rust and GPUI) for Windows, macOS and Linux. It drives coding agents over a protocol instead of writing its own agent loop, and it takes on the part other tools leave open: reviewing agent work, proving it with checks bound to the exact tree, landing it as a branch and pull request, and making sure nothing happens behind the person's back. It succeeds when one task goes from prompt to a verified pull request on all three systems, with every question, approval, cost and outbound request visible.

## Brand Personality

Calm, exact, trustworthy. It should feel like a well-made instrument: neutral surfaces, ink for the action, and one amber lamp that means "needs you". Copy is plain, specific and short. It says what will happen and what leaves the machine.

## Anti-references

- AI slop: gradient text, glass cards, hero metrics, identical card grids, decorative motion.
- Blue-accent SaaS dashboards; stat tiles, heatmaps and charts in the main flow.
- Frosted menus, shimmer loaders, "Approve all", and full-auto offered by default.
- Terminal UIs that guess state from text; desktop apps that are heavy when idle.
- Copying another product's look. AffectUI and similar pages are concept references only.

## Design Principles

1. One lamp: amber means "needs you" and nothing else; red means failure; green and red appear only in diffs and verification.
2. Nothing behind your back: no question is answered for the person, approvals fail closed, and every outbound request is listed.
3. Evidence over claims: "Verified" appears only when the runner measured the exact tree.
4. Never move the view under the person: streaming does not shift anything above the tail.
5. Keyboard first, the same on every OS, quiet when idle; motion stays smooth on weak machines and has a still pose for reduced motion.

## Accessibility & Inclusion

WCAG 2.2 AA. Text contrast at least 4.5:1 in light and dark. A visible focus ring on every control, and every action reachable by keyboard. Accessible names and roles for screen readers. Reduced motion respected: marks and the ring hold a still pose. Minimum target 24x24. State is never shown by colour alone: each nine-cell state has its own shape.
