# Manual walkthrough

Run `cargo run`, then type each line below and press Enter. One line = one Enter.

The school code is generated randomly each run, so wherever you see `<CODE>`,
type the `WEB3-XXXX` the program printed when you created the school.

---

## 1. Create a school (you become its manager)

```
1
Ada Obi
ada@web3academy.ng
08031234567
Web3 Academy
12 Admiralty Way, Lekki
```

Prints your school code and `MGR-001`, seeds 5 courses, and drops you straight
into the manager portal. **Write the code down.**

## 2. Manager: profile, then inspect a course's question set

```
1
2
y
2
```

`1` profile · `2` courses · `y` inspect one · `2` pick RUST.
You will see RUST's grading scale and all 10 questions with their answers.

## 3. Back to the main menu

```
0
```

## 4. A teacher registers themselves with the school code

```
3
r
<CODE>
Bola Ade
bola@web3academy.ng
08031234568
1
0
```

`3` teacher portal · `r` register · then their details. You become `TCH-001`.
`1` shows "the manager has not assigned you a course yet" — teachers do not
pick their own courses. `0` goes back.

## 5. Manager assigns RUST to that teacher

```
2
MGR-001
5
1
2
0
```

`2` manager login · `5` assign · `1` pick the teacher · `2` pick RUST.

## 6. A student registers themselves and enrols in two courses

```
4
r
<CODE>
Dami Ola
dami@web3academy.ng
08031234570
1
2
2
2
3
```

`4` student portal · `r` register · `1` profile · then `2`,`2` enrol in RUST
and `2`,`3` enrol in SOLIDITY.

## 7. Sit the RUST quiz — and fail it on purpose

```
3
1
2
n
2
y
zzz
1
n
zzz
2
zzz
```

`3` take a quiz · `1` pick RUST · then the ten answers. Only three are right, so
you score **30/100, grade F, FAILED**.

## 8. Check results, then retake and pass

```
4
3
1
y
2
n
2
n
impl
2
y
test
1
Result
4
5
0
```

`4` my results (attempt 1 only) · `3`,`1` retake · `y` confirm · then the ten
**correct** answers → **100/100, grade A**. `4` now shows both attempts with the
latest standing. `5` graduation status. `0` back.

### The RUST answer key

| # | Type | Question | Answer |
|---|---|---|---|
| 1 | choice | Which keyword makes a binding mutable? | `2` (mut) |
| 2 | true/false | Two mutable references at once | `n` |
| 3 | choice | Which type owns its heap-allocated text? | `2` (String) |
| 4 | true/false | Rust has a garbage collector | `n` |
| 5 | gap | Keyword that attaches methods to a type | `impl` |
| 6 | choice | Macro that prints a line | `2` (println!) |
| 7 | true/false | Option has exactly Some and None | `y` |
| 8 | gap | Cargo subcommand that runs tests | `test` |
| 9 | choice | Default integer type | `1` (i32) |
| 10 | gap | Enum holding Ok and Err | `Result` |

Gap answers ignore case, spacing and trailing punctuation — `IMPL.` is accepted.

## 9. Teacher clears the student for graduation

```
3
TCH-001
2
1
4
1
1
```

`2`,`1` roster for RUST · `4`,`1`,`1` mark graduated. It succeeds, then tells you
what is still outstanding elsewhere (SOLIDITY, not sat).

## 10. Edit the grading scale — a bad one, then a good one

A scale with a hole in it:

```
3
1
2
A
Top
80
100
F
Fail
0
69
80
```

Refused: `gap in the scale: nothing covers 70..=79`, and the old scale survives.

Now a valid one:

```
3
1
2
P
Pass
60
100
F
Fail
0
59
60
0
```

Saved, pass mark now 60. The student's stored score never changed — but their
**letter** will, because grades are derived through the current scale.

## 11. Manager's school-wide roll

```
2
MGR-001
10
0
0
```

RUST now reads `100 (P) pass 60` — same score, new scale, nothing migrated.
The final `0` exits.

---

# Things worth trying to break

Each should be refused with a specific message, leaving state untouched.

**Two teachers on one course.** Add a second teacher (manager menu `3`, then `y`),
then assign them a course that is already taken:

```
5
2
2
```

> `RUST is already assigned to TCH-001 — unassign them first`

Free it with `6` first and the assignment works.

**A third course for a student.** With a student already holding two, manager
menu `7`, pick them, pick any third course:

> `a student may not hold more than 2 courses`

**Graduating someone below the pass mark.** As the course's teacher, `4`, pick
the course and a student who failed:

> `score 30 is below the pass mark of 50 — cannot graduate`

**Touching another teacher's course.** Log in as a teacher who does *not* hold
RUST — the menus will not even list it, and the service refuses independently.

**A retake that loses a graduation.** Graduate a student, then have them re-sit
and fail:

> `this score is below the pass mark, so your graduation in RUST was revoked`

**Authoring your own course.** Manager menu `9`, give it a code and title, then
answer 10 questions. Stop early and it stays a draft nobody can enrol in.

**Bad input anywhere.** Type `abc` at a number prompt, `99` at a menu, a blank
line at a required field, `not-an-email` at the email prompt. Each re-prompts
with a specific reason instead of crashing.

**Ctrl-D at any prompt.** Exits cleanly with `Input closed — goodbye.` and
status 0 — no hang, no panic.
