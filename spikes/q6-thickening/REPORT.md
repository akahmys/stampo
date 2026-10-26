# Q6: does a thickening's φ change faster than the distance?

Measured 2026-10-24 by `cargo run --release` in this directory, against stampino at
775da51.

φ(p) = d(p) − τ(t*)/2, d the distance to a ruled surface and t* its nearest point's t,
taken from `stampino::surface::Ruled` and `stampino::law::value`. The surfaces span paths on
discs' maps at z = 0 and z = 3, ρ from 1.5 to 6, each path the line θ = k·m′. Points on a
grid 0.4 apart in x and y, 0.5 in z, kept where |φ| ≤ 1.5 (a band of 3 voxels of 0.5).
|∇φ| by central differences of 10⁻⁵; the pair ratio is |φ(p + h·eᵢ) − φ(p)|/h, h = 0.5.

| k at z = 0 / 3 | τ over t | points | max \|∇φ\| | points over 1 | max pair ratio |
| :--- | :--- | ---: | ---: | ---: | ---: |
| 0.7 / 0.7 | linear 0.4 to 1.2 | 2016 | 1.058 | 1284 | 1.001 |
| 0.7 / 0.7 | quadratic, 0.2 at the ends, 1.0 between | 1719 | 1.568 | 1215 | 1.144 |
| 0.7 / 0.7 | linear 0.2 to 2.0 | 2286 | 1.112 | 1429 | 1.012 |
| 0.7 / 1.1 | linear 0.4 to 1.2 | 2227 | 1.067 | 1451 | 1.005 |
| 0.7 / 1.1 | quadratic | 1929 | 1.628 | 1383 | 1.266 |
| 0.7 / 1.1 | linear 0.2 to 2.0 | 2515 | 1.250 | 1605 | 1.115 |
| 1.5 / 1.5 | linear 0.4 to 1.2 | 2588 | 1.053 | 1924 | 1.024 |
| 1.5 / 1.5 | quadratic | 2287 | 1.372 | 1821 | 1.190 |
| 1.5 / 1.5 | linear 0.2 to 2.0 | 2898 | 1.245 | 2105 | 1.083 |

**Answer: yes.** Wherever τ varies, |∇φ| exceeds 1, at most of the band's points, by up
to 63 % here; the worst lie near the thin leading edge, where τ changes fastest against
the path's speed, ∇φ = n − ½·τ′(t*)·∇t*. A region classified by φ at its centre as if φ
were a distance (ADR-0016) can then be called background or inside while a sample in it
lies in the band.

The run took 277 s for about 1.4·10⁵ nearest points, some 2 ms each in the release
profile.
