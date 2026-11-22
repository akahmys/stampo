# Q21: a blend's operands tied at its radius

The spike of the whole review's second listed item (ROADMAP.md §1), run 2026-11-22 against
a copy of stampino at a88c500 carrying `instrument.patch`, its plan approved by the owner in
the session. It reads no code from outside the repository.

## The question

ADR-0020's amendment of 2026-11-13 left a tie of a blend's operands at its radius: there
`csg::round`'s `(r − a).larger(0)` is zero, an operand found numerically has no gradient by
the dual number, and 0 · NaN makes the value's gradient not finite; the crossing is no
fillet, `rounded` asking both operands under the radius, and its normal falls back to the
deciding face's own; no test reached it. Does a crossing reach such a tie, and is its normal
right there?

## The rule for deciding, set before measuring

- None reached, over every crossing of the shapes below: the item is closed, ADR-0020
  saying no input found reaches it.
- Reached, each normal within 10⁻⁵ of the closed form's, the tolerance of the numerically
  found operand's normals in `crates/stampino/tests/hermite_blend.rs`: a unit adds a test
  holding it.
- Reached, a normal past that: a unit fixes it.

## How

`instrument.patch`, on a copy made by `git archive HEAD`, has `csg::round` note when an
operand equals the radius exactly, and `hermite.rs` log each crossing: its point, whether
its evaluation met such a tie, whether its value's gradient was finite, and the normal
written; `stampino::q21_take` hands the log over. `q21-blend-tie` builds
`hermite_blend.rs`'s beam and thickened plate, the plate found numerically, blended by
union, difference and intersection at radii of 0.25, 0.5, 0.75 and 1, at voxels of 0.25
and 0.5; and two blocks whose faces put an operand at the radius exactly on lattice edges,
both in closed form, a tie by construction. It sets each logged crossing that is tied, or
whose gradient is not finite, against the closed form's gradient, the rolling ball's join
of the operands' distances written apart from the code: where steps of 10⁻⁷ and 10⁻⁵ agree
within 10⁻⁶ rad, as `hermite_blend.rs` checks a normal, and by steps of 10⁻⁷ alone, since
at a tie the field is once differentiable, not twice, which the first test refuses.

```bash
git archive HEAD | tar -x -C <copy>; cd <copy>; patch -p1 < spikes/q21-blend-tie/instrument.patch
cp -r <repo>/spikes/q21-blend-tie spikes/; cd spikes/q21-blend-tie && cargo build
python3 <repo>/scripts/audit/timed.py --wait <copy>/spikes/q21-blend-tie/target/debug/q21-blend-tie
```

## Findings

- **Ties are reached, by an ordinary input.** The beam's faces lie on lattice planes, so
  at a voxel of 0.25 every radius, and at 0.5 the radii 0.5 and 1, put the beam at the
  radius exactly on some lattice edges: from 14 to 160 crossings a case, each with the
  value's gradient not finite, the plate being found numerically. The two blocks reach it
  as built, their gradient finite.
- **There the normal is off.** By steps of 10⁻⁷, a tied crossing's normal lies up to
  `5.58906093155064e-4` rad from the closed form's (h 0.5, r 0.5), where the plate's other
  crossings, untied, their normals the whole field's central differences, lie within
  `4.165890587946866e-5` rad (h 0.5, r 0.75). The few tied crossings the stricter test
  takes, 36 and 16, are exact. The blocks' tied normals lie within `2.1073424255447017e-8`
  rad: with a finite gradient the tie does no harm.
- **Why, as read (not measured):** with the gradient not finite, `hermite.rs` takes the
  deciding face's own normal, and only where that too is none the field's central
  differences, which the untied crossings of a numerically found shape take.
- The run took 8.34 s, holding 6930432 bytes at most.

By the rule, **a tie is reached and its normal is off past 10⁻⁵: a unit fixes it.**

## Not measured

- Blends of a scroll, a shell or a TPMS, and of two shapes found numerically.
- Whether the closed form at the tied crossings the stricter test refuses is smooth
  enough for steps of 10⁻⁷ to be its gradient within 10⁻⁵; the blocks' ties, of the same
  kind, give `2.1073424255447017e-8` rad.
- Which face decides each tied crossing.
