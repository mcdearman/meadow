# Work in progress, 2026-12-14

Where the unmerged branches stand, for whoever picks them up. This branch is
for reading, not for merging. Reproduced on master and nightly 739de6e unless
it says otherwise. Every change wants an independent audit before it is queued.

## `linux-glibc-floor` (pull request 153)

Linux releases built in an Ubuntu 22.04 container, so that they start on
Ubuntu 22.04 and Debian 12. Every check passed, the release builds among them;
the two publishing jobs skip themselves on a pull request. **Next:** audit. Look
hardest at the new `pull_request` trigger on `release.yml`: it must not be able
to publish, or hold a token that writes. Idyll's `release.yml` has the same
problem and can take the same fix.

## `silo-handler-stack` (pull request 152)

On Silo a `handle` runs its body on a stack segment of 256 MiB where `main` has
1 GiB, so recursion under a handler overflows at a quarter of the depth. The
first version (dfdbe30) gave every segment on `main` 1 GiB. Its audit asked for
a change: on Windows, 20,000 live segments went from 0.6 s to about 12 s. The
second (8b21ecc) makes only the first eight large. Its author was stopped before
reporting, so **nothing is known of its timings or tests**. **Next:** read its
CI, time 1,000, 10,000 and 20,000 live continuations on Windows against master,
and audit it again. `runtime-merge` has the same fixed size in
`glade/src/segments.rs` and needs whatever is settled on.

Do not hold more than 20,000 live segments on Windows, and do not look for the
limit there: a desktop stopped with a memory management error while a benchmark
was probably close to it. That was not proved to be the cause.

## `multishot-inner-resume`

A wrong answer with no error, on Glade and Silo: a `@many` operation resumed
twice through an inner handler that does work after its own resume runs that
work twice the second time (6016 where 6008 is right). **Unfinished and
untested:** the branch is the author's tree as it was when stopped. Most of it
is in `compiler/meadow-cut/src/lower.rs`; the programs in
`compiler/meadow-cut/tests/multishot/` are the cases. No root cause was written
down. **Next:** work out the cause from the change before trusting it, run the
cases on Glade (vm and jit), Silo and the interpreter, and show that programs
that resume once do not pay for the fix.

## `strata-soundness` (off `2ltt`, not master)

`strata-positivity.md`, beside this, has 17 points found from Idyll; 1 and 11
prove `Void`. Two commits are finished work on effect keys (point 11). The last,
marked WIP, is **unfinished and untested**; the tests are in
`Strata/src/Soundness.mw`. **Next:** go through the points against the branch,
open the pull request against `2ltt`, and tell Idyll of the new revision and any
change of interface. Never rewrite `2ltt`.

## Not started

- **MeadowBoot lacks two checks that the Rust front end has.** Programs in
  `pattern-checks/`. Compile them in a package: a file on its own goes to the
  Rust front end, which rejects them properly.
  - A `Vector` pattern other than `[]` (`Onevec`, `Tuple`, `Fallback`) compiles,
    and then the linked Cut says "`v1950` is not bound". It should say that a
    `Vector` pattern can only be the empty `[]`.
  - A pattern naming no constructor (`Noctor`) fails at link with "`meadow:Std/`
    needs a name after it". It should say the constructor is unknown.
- `arrayGetOr` on a negative index is reported to stop on Glade and Silo and to
  give the default in the Cut interpreter. Not checked.
- Whether `docs/CUT.md` should promise that descriptors can be compared
  (`prim eq(d, desc(ptr))`), which Idyll's lowering does. Not decided.
- `meadowup`: a `meadowup` shipped in a language's archive goes into `bin`
  without a check that it runs, so a broken one can replace a working one.
- `meadow-fmt`: writes in place, follows links when walking directories, and
  `--check` passes a file it refuses to format.
- Release assets have no `SHA256SUMS`.

## `wip/edge-back-to-nightly`

One commit on top of `edge`: its notes say `meadowup install nightly` goes back.
Do not push it to `edge` itself without meaning to: a push there publishes a
release.
