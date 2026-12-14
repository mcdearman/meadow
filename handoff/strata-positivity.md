# What Strata should take from Idyll's front/ (2026-12-12)

Found auditing meadow-lang/idyll#65. Each is done in `front/` beside the call into Strata, and in
`compiler/idyllic-typecheck`; each belongs in the kernel, so that Meadow's checker has it and
front/'s copies can go.

## 1. Strict positivity ignores effect rows and indices: proofs of `Void`

`Strata.Positivity.negative` has `Value.Comp a _ -> negative tc l a target`: the row is never
looked at. Nor is what a constructor makes. Four proofs, none with a recursion in it:

    effect Ask (a : Type) where { ask : () -> a }        -- through an effect's parameter
    data D = MkD (() -> Void ! Ask D)

    effect E where { get : () -> Thunk E }               -- what an operation gives back
    data Thunk (e : Effect) = T (() -> Void ! e)

    effect E where { put : ((() -> Void ! E) -> Void) -> Void }   -- to the left of an arrow in
                                                                  -- what one takes

    data Is : Effect -> Type where { IsA : Is (Ask X) }  -- through an index, which whoever
    data X : Type where                                  -- matches on it finds out
      MkX : {e : Effect} -> Is e -> (() -> Void ! e) -> X

(An earlier version of this note had a row as an argument position, with any mention in one
refused, and `checkEffects` for what operations give. That is NOT enough, as it looks at what an
operation takes nowhere, and refuses ordinary code: `fork : Task -> ()` with `data Task = Task (()
-> () ! Sched)`. It is to be forgotten.)

The right rule is one calculation over a module's data types and effects. `A ! E`, for `op : A ->
B`, is the tree `Tree = Done x | Op A (B -> Tree)`, and a handler is a fold over it. So, of what an
effect is made of:

- what an operation TAKES is a field: strictly positive;
- what it GIVES is to the left of an arrow: never;
- a row's labels and tails are strictly positive where the codomain is, and an effect's arguments go
  by the polarity of its parameters, computed as a data type's are (`Yield a` positive, `State s`
  not);
- an INDEX of what a constructor makes is never positive. It is an equation, which holds for one type
  and not for a larger. (But not the data type's own parameters given to a constructor in an index,
  the `a` of `x :: xs`: the kind says those already.)

Each type has an edge to each that it mentions, and a group that goes round is refused if a mention
in it is not strictly positive. The argument is written out at the top of
`compiler/idyllic-typecheck/src/positivity.rs`. `front/src/Positivity.mw` is Strata's module with it:
`Shape` has a part for each field, index, argument and result (`Part`), effects are shapes too
(`effectShape`), and the check runs once the operations are declared. What it still refuses with no
loop: a type in an argument of itself, `data T a = C (T (T a))`, as before; and a circle only through
a parameter that its type never uses.

## 2. `checkTermination` sees one group at a time

A recursion through a definition nested in another is in neither group's own calls, so both are
found to end:

    f : Nat -> Void
    f n = h n
      where
        h : Nat -> Void
        h Z = f n
        h (S m) = h m

`front/src/Closing.mw`'s `judgeNested` lifts each nested definition over everything around it and
gives the lot to `checkTermination` as one group. Strata could take the nested groups with the outer
one. `checkTermination` also makes a group unfold as it answers; a version that only answers would
save front/ putting `tc.transparent` back.

## 3. Universes: a metavariable solved with another

`Unify.violation` asks `sortOf` of the solution when it is found, and a solution that is itself a
metavariable has no sort yet, so `?a : Type` solved with `?b : Type 1`, later `Type`, is let by.
front/ asks again once the declaration is closed (`Closing.checkSolutions`, which copies `violation`
and `rowIsMany`: exporting them would do).

## 4. `prune` is stricter than it need be

`Unify.prune` refuses unless the type of the metavariable mentions nothing of its context. It is
enough that it, and the types of the variables kept, mention none of those dropped. front/ does that
beside `subtype` (`Elab.narrow`).

## 5. `Strata.Check` does not refine on a `Bool` literal

`f : (b : Bool) -> So b -> Int; f True p = 1` is accepted by both elaborators and rejected by
`recheck`. Known (see the notes on the aliasing work); listed here so that it is all in one place.

## 6. `Strata.Check` has no type for a lambda that is an argument inferred by position

`second (app (Fn Z (\n -> n + 1) 41 : Fn Nat (\k -> Int)))`, at the top, with `app : Fn a b ->
Sigma a b` and `second : (s : Sigma a b) -> b (first s)`, is accepted by both elaborators and
rejected by Strata.Check: `unannotated-lambda: \_ -> Int`. The lambda is the type family `b`, which
reaches it where it infers a type rather than checks one. As before this branch; nothing here
depends on it.

## 7. `checkTermination` is exponential in the number of parameters

It closes whole matrices, and keeps all of them. With a local definition looked at with what is
around it as parameters (2), and gaps between each two `Int`s, two local helpers that call each other
under a function of four `Int`s took 5 s. `front/src/Termination.mw` is the module with: a summary
that has one source for each of the callee's parameters (an argument comes from one at most) in place
of a matrix; the parameters that go round no loop smaller left out; and of two ways between the same
definitions only one that says less kept. It accepts the same, but for `mostGaps`, now 12, and takes
no time. A call closed under composition is composed with the calls there were only.

## 8. Evaluation of a recursion under what is given back does not end

`Eval.unfold` unfolds a transparent definition when its case tree can choose, and `f x = 1 + (case x
of N a b -> f a; ..)` has no case at its head, so it always can. `quote` of `f x`, for a variable `x`,
then goes for ever into the alternatives, as does comparing `P (f x)` with another type. front/ and
the Rust compiler no longer read such a definition back to export it (`Compiled.exportUnfold` gives
it as it was written), which was how an ordinary program met this; a type that mentions `f x` still
overflows the stack in both. It should unfold only where the `case`s its recursive calls are under can
choose as well.

## 9. A type matched on before its constructors are declared

`Tc.datas` has a type's constructors from when its kind is declared, and `Cases` finds none of them
declared. So `impossible` was believed of a `Nat` in a kind of the same batch, `data B : A (let { f :
Nat -> Void; f n impossible } in f) -> Type`. front/ asks that all of them are declared first
(`Matching.wholeData`).

## 10. Unification solves a variable for a type with a computation

`run : {b : Type} -> (() -> b) -> Int` at `bad : () -> Int ! Abort` finds `b := Int ! Abort`, and the
call does nothing as far as its type says. front/ looks at what each metavariable was solved with when
a declaration is closed (`Closing.checkSolutions`); `Unify.solve` could refuse it there and then.

(11 to 16: found with meadow-lang/idyll's `soundness` branch, 2026-12-13.)

## 11. PROVES `Void`: `Eval.effectKey` says nothing of a stuck `case`'s alternatives

Two effects are the same if their keys are, and a `case` that waits is `" Case"` in a key, whatever it
gives. So with `Ask` at two different types, each a `case` on the same variable, one is taken for the
other, and handled as it:

    data Void
    effect Ask (a : Type) where
      ask : () -> a
    f : (b : Bool) -> (() -> Void ! Ask (case b of { True -> Void; False -> Int }))
                   -> (() -> Void ! Ask (case b of { True -> Int; False -> Void }))
    f b g = g
    run : (() -> Void ! Ask Int) -> Void
    run t = handle t () with
      ask _ k -> k 3
    bad : Void
    bad = run (f True (\_ -> ask ()))

Plainer still, every function's type has the one key, `"@pi"`:

    data Void
    effect Ask (a : Type) where
      ask : () -> a
    run : (() -> Void ! Ask (() -> Int)) -> Void
    run t = handle t () with
      ask u k -> k (\v -> 3)
    bad : Void
    bad = run (\u -> (ask {() -> Void} ()) ())

and so `State A` is `State B` for any two function types, which ties a knot through a `State` too.
A patch written for Idyll puts it right (`keyUnder` in `Strata/src/Eval.mw`)
copy is beside it): with it front/ agrees with the Rust compiler on all of these.

front/ and `recheck` accept it; the Rust compiler refuses it. `Va.atomKey` has `" case@" ++ the number
of alternatives`, with the same trouble for what is keyed by it (a grade). The key has to say what the
alternatives are: each run on variables of its own past every level, `n` further on for the `n` bound
by the alternatives around it, and keyed in turn (`effect_key_under` in
`compiler/idyllic-typecheck/src/eval.rs`). Only equal keys make two rows equal, so it should not go by
names, nor by what is not the same when made twice. front/ cannot put this right itself: `rowInto` and
`Unify` use it.

## 12. What a recursive `let` inside a type stands for

`Positivity` looks at `f n` for a recursion `f` defined in a constructor's type and sees a constant.
`let { f : Nat -> Type; f Z = Bad -> Void; .. } in (n : Nat) -> f n -> Bad` hides `Bad`. The copy in
front/ looks in `recDefs` (`madeOf`).

## 13. A recursion inside a definition is one for each thing that is given

`k t n = g n where g Z = Sg t Refl; ..` had one constant `g` for every `t`, so `k Z Z` and `k (S Z) Z`
had the same first half, and `Z` was `S Z`. A reference to one names the variables around it, as
arguments (`Elab.declareRecursive`), and its type as a constant is a function of them. `Check` takes
the terms with them.

## 14. `checkTermination` reads a normal form

What normalising throws away is computed all the same: `f n = let u = f n in 3`. front/ has `Trace`
beside `Termination`, and `Calls`, which looks at what a definition gives itself to with it, at each
method of an instance apart, and into a recursion inside another definition.

## 15. An `Int` wraps

`Slot.Up`, `Down` and `Gap` took any step that is bounded: `i + 2` under `i < n` may be past the
largest, and `i + 1` under `i <= n`.

## 16. `Eval.choose`, `unfold` and `opened` are not `@pub`

`Trace` has copies of the first two. It would do without, could it use them.

## 17. A resumption's type in `Check` is not the elaborator's

The elaborator has `k : (y : [1] a) -> r`, and `Check` takes it to be `a -> r` in a clause. So `Just k`
at `Maybe ((y : [1] a) -> r)` is rejected, and so is a local recursion in the clause, now that it is
given what is around it (13). `BEYOND_STRATA` in `compiler/idyllic/tests/front.rs` has two programs for it.
