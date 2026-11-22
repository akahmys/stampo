# Q21: a blend's operands tied at its radius

The spike of the whole review's second listed item (ROADMAP.md §1), run 2026-11-22 against
a copy of stampino carrying `instrument.patch`, its plan approved by the owner in the
session; its second run, `paths.rs`, added the same day when planning the fix, corrected
what the first was read to show. It reads no code from outside the repository.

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
its evaluation met such a tie, whether its value's gradient was finite, the normal written,
and by which path it was taken (`paths.rs`'s header lists the codes); `stampino::q21_take`
hands the log over. `q21-blend-tie` builds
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
python3 <repo>/scripts/audit/timed.py --wait <copy>/spikes/q21-blend-tie/target/debug/paths
```

## Findings

- **Ties are reached, by an ordinary input.** The beam's faces lie on lattice planes, so
  at a voxel of 0.25 every radius, and at 0.5 the radii 0.5 and 1, put the beam at the
  radius exactly on some lattice edges: from 14 to 160 crossings a case, each with the
  value's gradient not finite, the plate being found numerically. The two blocks reach it
  as built, their gradient finite.
- **The first run read a defect that is not there.** By steps of 10⁻⁷, a tied crossing's
  normal lies up to `5.58906093155064e-4` rad from the closed form's (h 0.5, r 0.5); the
  first run set this against the plate's untied crossings where the closed form is smooth,
  within `4.165890587946866e-5` rad (h 0.5, r 0.75), two different measures, and read the
  difference as the tie's. The few tied crossings the stricter test takes, 36 and 16, are
  exact. The blocks' tied normals lie within `2.1073424255447017e-8` rad.
- **The second run shows the paths** (`paths.rs`). A tied crossing the plate decides takes
  the field's central differences, code 13, as the plate's untied crossings do: its
  gradient and its face's normal are both none, the 0 · NaN changing nothing. A tied
  crossing the beam decides takes the beam's face normal, code 2, within
  `9.996002811937589e-8` rad. By the same measure, steps of 10⁻⁷ at every point, the
  plate's untied crossings by central differences lie up to `3.534832131938661e-4` rad off
  (h 0.5, r 0.25), of the order of the tied ones. The first run's reading, that the tie
  takes the face's normal first, was wrong.
- **What remains, as read (not measured):** central differences of a thousandth of a voxel
  taken across a point where the field is once differentiable, not twice, as at a tie or
  by a fillet, are off by the order of their step; a numerically found shape's normal
  carries that wherever such a point is near, tied or not.
- The runs took 6.90 s and 7.82 s.

By the rule as first read, a fix was to follow; the second run showed the tie's normal
taken as an untied crossing's, so **no defect of the tie is found, and the item is closed**
(the owner, 2026-11-22). The central differences' error near such points goes with the
review's item on a thickening's law, a field changing faster than its gradient shows.

## Not measured

- Blends of a scroll, a shell or a TPMS, and of two shapes found numerically.
- Whether the closed form at the tied crossings the stricter test refuses is smooth
  enough for steps of 10⁻⁷ to be its gradient within 10⁻⁵; the blocks' ties, of the same
  kind, give `2.1073424255447017e-8` rad.
- That the central differences' step accounts for the error, by varying it.
