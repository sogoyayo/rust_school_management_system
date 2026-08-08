# Rust School Management System

An interactive, terminal-driven school manager written for a Rust bootcamp —
**standard library only, no dependencies at all.**

One process hosts many schools. Somebody creates a school and becomes its sole
manager; teachers and students join with that school's code; the manager wires
teachers to courses; students enrol and sit a ten-question quiz; the course's
teacher clears them to graduate.

```bash
cargo run
```

See [WALKTHROUGH.md](WALKTHROUGH.md) for a keystroke-by-keystroke tour.

## Design

Four layers, dependencies pointing one way only:

| Layer | Responsibility |
|---|---|
| `cli` | Prompts, menus, rendering — the only code that knows a terminal exists |
| `services` | Use cases and every business rule |
| `registry` | In-memory state, multi-tenant |
| `domain` | Types, enums, scoring — no I/O, no state |

Because the rules never touch stdin, each one is provable by a three-line unit
test rather than by driving a menu. Every service re-checks its preconditions
even where the menus already make the bad path unreachable.

### Rules the system enforces

- One manager per school, fixed at creation
- A course has at most one teacher; a teacher may hold any number of courses
- A student holds one or two courses, never three
- Only the assigned teacher may rescale a course or clear a student
- Graduation is refused below the course's pass mark, with both numbers named
- Retakes are unlimited and the latest attempt is the live result
- A grading scale must cover 0–100 with no gaps or overlaps
- No ID from one school can be used at another

### Notable choices

**Grades are derived, never stored.** An attempt keeps only its raw score; the
letter is computed through the course's *current* scale. Editing a scale
re-grades the whole course instantly, and a stale grade is not representable.

**Typed identifiers.** `TeacherId`, `StudentId` and friends are distinct
newtypes, so passing one where another is expected is a compile error rather
than a runtime mystery.

**The question bank is `const` data.** Fifty questions live in the binary's
read-only section as `&'static str`; creating a school copies `Cow::Borrowed`
pointers rather than allocating prose.

## Testing

```bash
cargo test
cargo clippy --all-targets -- -D warnings
cargo llvm-cov --ignore-filename-regex 'src/(main|app|cli/(render|portals))' --fail-under-lines 90
```

Every rule has a passing *and* a failing test. `tests/isolation.rs` is
table-driven over every service entry point, so adding a service without an
isolation test shows up as a failure.
