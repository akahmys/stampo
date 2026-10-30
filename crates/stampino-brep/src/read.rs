//! STEP read through OpenCASCADE's DRAWEXE, run as a program (ARCHITECTURE.md §6,
//! ADR-0030): each face triangulated and written as a binary STL, with its name where every
//! face has one, then joined into one triangulation, checked closed, in the caller's unit.
//!
//! DRAWEXE runs in a scratch directory of its own, on a copy of the file, so that no path
//! reaches its Tcl. What it writes is read as untrusted input: each STL's length against its
//! count, every coordinate finite, the faces and triangles within the limits, and the
//! triangles joined by their vertices' bits into a surface whose every edge meets its
//! reverse once (docs/tools/opencascade.md).

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use stampino::Unit;

use crate::error::{FaceProblem, ReadError, Size};

/// The Tcl DRAWEXE runs, after lines setting `deflection` in millimetres, the unit
/// OpenCASCADE reads into, and the most `faces` and `triangles`: the file `in.stp` read into
/// a document with its faces' names, its shape triangulated, and each face written as
/// `<k>.stl`, k from 1. Where every face has a label, the faces are the labels', each with
/// its name in `<k>.name`; otherwise the shape's own faces, unnamed. The last line says how
/// many faces, and whether named.
///
/// What costs is triangulating, and its cost grows as the deflection shrinks against the
/// shape, which the file sets: so the faces are counted, and the deflection held to at
/// least a hundred-thousandth of the bounding box's diagonal, before it, and the triangles
/// counted after it, before any is written; past one, the last line says which
/// (docs/tools/opencascade.md).
const SCRIPT: &str = r#"
pload MODELING OCAF XDE DATAEXCHANGE
param read.stepcaf.subshapes.name 1
ReadStep D in.stp
XGetOneShape s D
set n [llength [explode s F]]
if {$n > $faces} {
    puts "REFUSED faces"
    exit
}
lassign [bounding s] x0 y0 z0 x1 y1 z1
set least [expr {1e-5 * sqrt(($x1 - $x0) ** 2 + ($y1 - $y0) ** 2 + ($z1 - $z0) ** 2)}]
if {$deflection < $least} {
    puts "REFUSED deflection $least"
    exit
}
incmesh s $deflection
dlog reset
dlog on
trinfo s
set info [dlog get]
dlog off
if {![regexp {([0-9]+) triangles} $info -> t] || $t > $triangles} {
    puts "REFUSED triangles"
    exit
}
set labels {}
foreach e [regexp -all -inline -line {^0:1:1(?::[0-9]+)+} [XDumpDF D]] {
    if {[catch {XGetShape g D $e}] == 0 && [string match "*FACE*" [whatis g]]} {
        lappend labels $e
    }
}
set named [expr {[llength $labels] == $n ? 1 : 0}]
for {set k 1} {$k <= $n} {incr k} {
    if {$named} {
        set e [lindex $labels [expr {$k - 1}]]
        XGetShape f D $e
        writestl f $k.stl 1
        set name {}
        catch {set name [GetName D $e]}
        set h [open $k.name w]
        fconfigure $h -encoding utf-8
        puts -nonewline $h $name
        close $h
    } else {
        writestl s_$k $k.stl 1
    }
}
puts "RESULT $n $named"
exit
"#;

/// A binary STL's header and count, and each triangle's record.
const HEADER: usize = 84;
const RECORD: usize = 50;

/// How much of DRAWEXE's standard output is read, from its end.
const SAID: u64 = 64 << 10;

/// What a reader takes at most.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadLimits {
    /// The file's bytes.
    pub bytes: u64,
    /// Faces.
    pub faces: usize,
    /// Triangles, all the faces' together.
    pub triangles: usize,
    /// DRAWEXE's running time, in seconds.
    pub seconds: u64,
}

impl ReadLimits {
    /// What [`read`] takes: 64 MiB, 2¹⁶ faces, 2²² triangles, 300 seconds.
    pub const DEFAULT: Self =
        Self { bytes: 64 << 20, faces: 1 << 16, triangles: 1 << 22, seconds: 300 };
}

impl Default for ReadLimits {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// The faces' names, where every face of the file has a label in OpenCASCADE's document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Names {
    /// Some face has none: no face is named.
    Unnamed,
    /// Each face's name, in the faces' order, empty where its label has none.
    Named(Vec<String>),
}

/// A STEP file's triangulation: its points in the caller's unit, its triangles, each
/// anticlockwise seen from outside, and the face each came from.
#[derive(Debug, Clone, PartialEq)]
pub struct Triangulation {
    positions: Vec<[f64; 3]>,
    triangles: Vec<[u32; 3]>,
    faces: Vec<u32>,
    face_count: usize,
    names: Names,
}

impl Triangulation {
    /// The points, each once.
    #[must_use]
    pub fn positions(&self) -> &[[f64; 3]] {
        &self.positions
    }

    /// The triangles, as indices into [`Triangulation::positions`].
    #[must_use]
    pub fn triangles(&self) -> &[[u32; 3]] {
        &self.triangles
    }

    /// The face each triangle came from, numbered from 0.
    #[must_use]
    pub fn faces(&self) -> &[u32] {
        &self.faces
    }

    /// How many faces the file has.
    #[must_use]
    pub const fn face_count(&self) -> usize {
        self.face_count
    }

    /// The faces' names.
    #[must_use]
    pub const fn names(&self) -> &Names {
        &self.names
    }
}

/// Reads STEP by running OpenCASCADE's DRAWEXE.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reader {
    program: PathBuf,
    limits: ReadLimits,
}

impl Default for Reader {
    fn default() -> Self {
        Self { program: PathBuf::from("DRAWEXE"), limits: ReadLimits::DEFAULT }
    }
}

/// `path`'s STEP triangulated to within `deflection` of its faces, both in `unit`, by
/// `DRAWEXE` found on the `PATH`, under [`ReadLimits::DEFAULT`].
///
/// # Errors
///
/// As [`Reader::read`].
pub fn read(path: &Path, unit: Unit, deflection: f64) -> Result<Triangulation, ReadError> {
    Reader::default().read(path, unit, deflection)
}

impl Reader {
    /// A reader running `program` in place of `DRAWEXE` found on the `PATH`.
    #[must_use]
    pub fn with_program(self, program: impl Into<PathBuf>) -> Self {
        Self { program: program.into(), ..self }
    }

    /// A reader under `limits`.
    #[must_use]
    pub fn with_limits(self, limits: ReadLimits) -> Self {
        Self { limits, ..self }
    }

    /// `path`'s STEP triangulated to within `deflection` of its faces, both in `unit`.
    ///
    /// # Errors
    ///
    /// [`ReadError::Deflection`] for a deflection not positive and finite;
    /// [`ReadError::TooFine`] for one finer than the shape allows; [`ReadError::File`] for
    /// a file or scratch directory not read or written; [`ReadError::NoProgram`] when the
    /// program does not run; [`ReadError::NotRead`] when it reads no shape;
    /// [`ReadError::TooLarge`] past the limits, the program stopped at its time;
    /// [`ReadError::Face`] for a face's triangulation not taken; [`ReadError::Open`] for
    /// triangles that do not close.
    pub fn read(
        &self,
        path: &Path,
        unit: Unit,
        deflection: f64,
    ) -> Result<Triangulation, ReadError> {
        if !(deflection.is_finite() && deflection > 0.0) {
            return Err(ReadError::Deflection(deflection));
        }
        let bytes = std::fs::metadata(path).map_err(file(path))?.len();
        if bytes > self.limits.bytes {
            return Err(ReadError::TooLarge { what: Size::Bytes, limit: self.limits.bytes });
        }
        let scratch = Scratch::new()?;
        let dir = scratch.path();
        std::fs::copy(path, dir.join("in.stp")).map_err(file(path))?;
        let millimetres = deflection * unit.metres() / Unit::Millimetre.metres();
        let ReadLimits { faces, triangles, .. } = self.limits;
        let script = dir.join("read.tcl");
        let set = format!(
            "set deflection {millimetres:e}\nset faces {faces}\nset triangles {triangles}\n"
        );
        std::fs::write(&script, format!("{set}{SCRIPT}")).map_err(file(&script))?;
        let stdout = self.run(dir)?;
        // No file is read past what the limits let through: one longer is refused by its
        // length.
        let file = |face: usize, part: Part| {
            let (suffix, most) = match part {
                Part::Triangles => ("stl", RECORD.saturating_mul(triangles).saturating_add(HEADER)),
                Part::Name => ("name", usize::try_from(self.limits.bytes).unwrap_or(usize::MAX)),
            };
            let most = u64::try_from(most).unwrap_or(u64::MAX).saturating_add(1);
            let opened = File::open(dir.join(format!("{}.{suffix}", face + 1))).ok()?;
            let mut bytes = Vec::new();
            opened.take(most).read_to_end(&mut bytes).ok()?;
            Some(bytes)
        };
        take(&stdout, file, unit, self.limits)
    }

    /// The program run in `dir` on its `read.tcl`, stopped past the limit of seconds, and
    /// the end of what it wrote to its standard output.
    fn run(&self, dir: &Path) -> Result<Vec<u8>, ReadError> {
        let said = dir.join("said.txt");
        let out = File::create(&said).map_err(file(&said))?;
        let mut child = Command::new(&self.program)
            .args(["-b", "-f", "read.tcl"])
            .current_dir(dir)
            .stdin(Stdio::null())
            .stdout(out)
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| ReadError::NoProgram { program: self.program.clone(), kind: e.kind() })?;
        let deadline = Instant::now().checked_add(Duration::from_secs(self.limits.seconds));
        loop {
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) if deadline.is_none_or(|d| Instant::now() < d) => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                waited => {
                    child.kill().unwrap_or_default();
                    child.wait().map_err(file(&self.program))?;
                    waited.map_err(file(&self.program))?;
                    return Err(ReadError::TooLarge {
                        what: Size::Seconds,
                        limit: self.limits.seconds,
                    });
                }
            }
        }
        let mut opened = File::open(&said).map_err(file(&said))?;
        let length = opened.metadata().map_err(file(&said))?.len();
        opened.seek(SeekFrom::Start(length.saturating_sub(SAID))).map_err(file(&said))?;
        let mut bytes = Vec::new();
        opened.take(SAID).read_to_end(&mut bytes).map_err(file(&said))?;
        Ok(bytes)
    }
}

/// A file DRAWEXE writes for each face.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// Its triangles, a binary STL.
    Triangles,
    /// Its name, UTF-8, where every face is named.
    Name,
}

/// What DRAWEXE gave back taken as [`Reader::read`] takes it: its standard output, and each
/// face's files, numbered from 0, from `file`, `None` for one not written. Public so that it
/// is fuzzed (TESTING.md T6) apart from the program.
///
/// # Errors
///
/// [`ReadError::NotRead`] for output without its result line; [`ReadError::TooFine`] and
/// [`ReadError::TooLarge`] where the output says the deflection or faces or triangles were
/// refused, or past `limits`' faces or triangles; [`ReadError::Face`] for a face's file missing, of
/// the wrong length, not finite or not UTF-8; [`ReadError::Open`] for triangles that do not
/// close.
pub fn take(
    stdout: &[u8],
    mut file: impl FnMut(usize, Part) -> Option<Vec<u8>>,
    unit: Unit,
    limits: ReadLimits,
) -> Result<Triangulation, ReadError> {
    let factor = Unit::Millimetre.metres() / unit.metres();
    let (count, named) = result(&String::from_utf8_lossy(stdout), factor, limits)?;
    if count > limits.faces {
        return Err(ReadError::TooLarge { what: Size::Faces, limit: limit(limits.faces) });
    }
    let mut join = Join::new(factor, limits.triangles);
    let mut names = Vec::new();
    for face in 0..count {
        let missing = ReadError::Face { face, problem: FaceProblem::Missing };
        join.face(face, &file(face, Part::Triangles).ok_or(missing.clone())?)?;
        if named {
            let name = file(face, Part::Name).ok_or(missing)?;
            let name = String::from_utf8(name)
                .map_err(|_| ReadError::Face { face, problem: FaceProblem::Name })?;
            names.push(name);
        }
    }
    let names = if named { Names::Named(names) } else { Names::Unnamed };
    join.close(count, names)
}

/// The error for `path` not read or written.
fn file(path: &Path) -> impl Fn(std::io::Error) -> ReadError + '_ {
    move |e| ReadError::File { path: path.to_owned(), kind: e.kind() }
}

/// A limit as the error states it.
fn limit(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

/// The faces and whether they are named, from DRAWEXE's last `RESULT` line; what its last
/// `REFUSED` line refused, the least deflection in millimetres scaled by `factor`; or what
/// it said last when it gave neither.
fn result(stdout: &str, factor: f64, limits: ReadLimits) -> Result<(usize, bool), ReadError> {
    let line = stdout
        .lines()
        .map(str::trim)
        .rfind(|l| l.starts_with("RESULT ") || l.starts_with("REFUSED "));
    let words: Vec<&str> = line.map(|l| l.split_whitespace().collect()).unwrap_or_default();
    match words.as_slice() {
        ["RESULT", count, named] => match (count.parse::<usize>(), *named) {
            (Ok(count), "0") => Ok((count, false)),
            (Ok(count), "1") => Ok((count, true)),
            _ => Err(not_read(stdout)),
        },
        ["REFUSED", "faces"] => {
            Err(ReadError::TooLarge { what: Size::Faces, limit: limit(limits.faces) })
        }
        ["REFUSED", "triangles"] => {
            Err(ReadError::TooLarge { what: Size::Triangles, limit: limit(limits.triangles) })
        }
        ["REFUSED", "deflection", least] => match least.parse::<f64>() {
            Ok(least) if least.is_finite() && least > 0.0 => {
                Err(ReadError::TooFine { least: least * factor })
            }
            _ => Err(not_read(stdout)),
        },
        _ => Err(not_read(stdout)),
    }
}

fn not_read(stdout: &str) -> ReadError {
    let said = stdout.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("");
    ReadError::NotRead { said: said.chars().take(200).collect() }
}

/// The faces' triangles joined by their vertices' bits.
struct Join {
    /// Millimetres to the caller's unit.
    factor: f64,
    /// The most triangles.
    most: usize,
    points: BTreeMap<[u32; 3], u32>,
    positions: Vec<[f64; 3]>,
    triangles: Vec<[u32; 3]>,
    faces: Vec<u32>,
}

impl Join {
    const fn new(factor: f64, most: usize) -> Self {
        Self {
            factor,
            most,
            points: BTreeMap::new(),
            positions: Vec::new(),
            triangles: Vec::new(),
            faces: Vec::new(),
        }
    }

    /// Face `face`'s binary STL, its triangles added; one with two corners at one point,
    /// rounded to `f32`, left out, since it bounds nothing.
    fn face(&mut self, face: usize, bytes: &[u8]) -> Result<(), ReadError> {
        let refused = |problem| ReadError::Face { face, problem };
        let count =
            bytes.get(80..HEADER).and_then(|b| <[u8; 4]>::try_from(b).ok()).map(u32::from_le_bytes);
        let count =
            count.and_then(|c| usize::try_from(c).ok()).ok_or(refused(FaceProblem::Length))?;
        if count > self.most.saturating_sub(self.triangles.len()) {
            return Err(ReadError::TooLarge { what: Size::Triangles, limit: limit(self.most) });
        }
        let body = bytes.get(HEADER..).ok_or(refused(FaceProblem::Length))?;
        if Some(body.len()) != count.checked_mul(RECORD) {
            return Err(refused(FaceProblem::Length));
        }
        let number = u32::try_from(face).map_err(|_| refused(FaceProblem::Length))?;
        let (records, _) = body.as_chunks::<RECORD>();
        for record in records {
            // The normal's three floats, then the corners' nine.
            let corners = record.get(12..48).map(<[u8]>::as_chunks::<4>);
            let floats: Vec<f32> = corners
                .map(|(c, _)| c.iter().copied().map(f32::from_le_bytes).collect())
                .unwrap_or_default();
            let &[ax, ay, az, bx, by, bz, cx, cy, cz] = floats.as_slice() else {
                return Err(refused(FaceProblem::Length));
            };
            if !floats.iter().all(|f| f.is_finite()) {
                return Err(refused(FaceProblem::NotFinite));
            }
            let corners = [[ax, ay, az], [bx, by, bz], [cx, cy, cz]].map(|p| self.point(p));
            let [a, b, c] = corners;
            if a != b && b != c && c != a {
                self.triangles.push(corners);
                self.faces.push(number);
            }
        }
        Ok(())
    }

    /// The point's number, a new one for bits not met before; −0 is +0.
    fn point(&mut self, p: [f32; 3]) -> u32 {
        let p = p.map(|c| c + 0.0);
        let next = u32::try_from(self.positions.len()).unwrap_or(u32::MAX);
        let factor = self.factor;
        *self.points.entry(p.map(f32::to_bits)).or_insert_with(|| {
            self.positions.push(p.map(|c| f64::from(c) * factor));
            next
        })
    }

    /// The triangulation, if every directed edge meets its reverse once.
    fn close(self, face_count: usize, names: Names) -> Result<Triangulation, ReadError> {
        let mut edges: BTreeMap<(u32, u32), usize> = BTreeMap::new();
        for &[a, b, c] in &self.triangles {
            for edge in [(a, b), (b, c), (c, a)] {
                *edges.entry(edge).or_default() += 1;
            }
        }
        let unmatched = edges.keys().filter(|(a, b)| !edges.contains_key(&(*b, *a))).count();
        let doubled = edges.values().filter(|n| **n > 1).count();
        if unmatched > 0 || doubled > 0 {
            return Err(ReadError::Open { unmatched, doubled });
        }
        let Self { positions, triangles, faces, .. } = self;
        Ok(Triangulation { positions, triangles, faces, face_count, names })
    }
}

/// A directory of its own under the system's, removed when dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Result<Self, ReadError> {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("stampino-read-{}-{n}", std::process::id()));
        std::fs::create_dir(&path)
            .map_err(|e| ReadError::File { path: path.clone(), kind: e.kind() })?;
        Ok(Self(path))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap_or_default();
    }
}

#[cfg(test)]
mod tests {
    use super::{Join, Names, ReadLimits, result};
    use crate::error::{FaceProblem, ReadError, Size};

    /// A binary STL of `triangles`, its normals zero.
    fn stl(triangles: &[[[f32; 3]; 3]]) -> Vec<u8> {
        let mut bytes = vec![0_u8; 80];
        bytes.extend(u32::try_from(triangles.len()).unwrap().to_le_bytes());
        for t in triangles {
            bytes.extend([0_u8; 12]);
            bytes.extend(t.iter().flatten().flat_map(|c| c.to_le_bytes()));
            bytes.extend([0_u8; 2]);
        }
        bytes
    }

    /// A tetrahedron's four faces, each anticlockwise seen from outside.
    fn tetrahedron() -> [[[f32; 3]; 3]; 4] {
        let (o, x, y, z) = ([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
        [[o, y, x], [o, x, z], [o, z, y], [x, y, z]]
    }

    /// Four faces of one triangle each join into four points, closed, numbered by face and
    /// scaled by the factor; with a face left out, three edges lack their reverse; with one
    /// turned over, its three edges run as its neighbours' do, each twice, and none of them
    /// has its reverse.
    #[test]
    fn faces_join_by_their_points_and_must_close() {
        let mut join = Join::new(0.1, 100);
        for (face, t) in tetrahedron().iter().enumerate() {
            join.face(face, &stl(&[*t])).unwrap();
        }
        let mesh = join.close(4, Names::Unnamed).unwrap();
        assert_eq!((mesh.positions().len(), mesh.triangles().len()), (4, 4));
        assert_eq!(mesh.faces(), [0, 1, 2, 3]);
        assert!(mesh.positions().contains(&[0.1, 0.0, 0.0]), "{:?}", mesh.positions());
        let mut open = Join::new(1.0, 100);
        for (face, t) in tetrahedron().iter().take(3).enumerate() {
            open.face(face, &stl(&[*t])).unwrap();
        }
        assert_eq!(
            open.close(3, Names::Unnamed),
            Err(ReadError::Open { unmatched: 3, doubled: 0 })
        );
        let mut turned = Join::new(1.0, 100);
        let [a, b, c, mut d] = tetrahedron();
        d.swap(0, 1);
        for (face, t) in [a, b, c, d].iter().enumerate() {
            turned.face(face, &stl(&[*t])).unwrap();
        }
        assert_eq!(
            turned.close(4, Names::Unnamed),
            Err(ReadError::Open { unmatched: 3, doubled: 3 })
        );
    }

    /// A triangle with two corners at one point bounds nothing and is left out; −0 and +0
    /// are one point.
    #[test]
    fn a_degenerate_triangle_is_left_out_and_zero_has_one_sign() {
        let mut join = Join::new(1.0, 100);
        let [first, ..] = tetrahedron();
        let negative = first.map(|p| p.map(|c| if c == 0.0 { -0.0 } else { c }));
        join.face(0, &stl(&[negative, [[0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0]]]))
            .unwrap();
        assert_eq!(join.triangles.len(), 1);
        assert_eq!(join.positions.len(), 3);
    }

    /// An STL shorter or longer than its count says, a coordinate not finite, and triangles
    /// past the limit are refused, the face named.
    #[test]
    fn a_face_s_stl_is_checked() {
        let [t, ..] = tetrahedron();
        let mut bytes = stl(&[t]);
        bytes.push(0);
        let length = Err(ReadError::Face { face: 2, problem: FaceProblem::Length });
        assert_eq!(Join::new(1.0, 100).face(2, &bytes), length);
        assert_eq!(Join::new(1.0, 100).face(2, &bytes[..bytes.len() - 2]), length);
        assert_eq!(Join::new(1.0, 100).face(2, &bytes[..83]), length);
        let mut nan = t;
        nan[1][2] = f32::NAN;
        let refused = Err(ReadError::Face { face: 2, problem: FaceProblem::NotFinite });
        assert_eq!(Join::new(1.0, 100).face(2, &stl(&[nan])), refused);
        let past = Join::new(1.0, 1).face(0, &stl(&[t, t]));
        assert_eq!(
            past,
            Err(ReadError::TooLarge { what: crate::error::Size::Triangles, limit: 1 })
        );
    }

    /// The last `RESULT` line gives the faces and whether named, and a `REFUSED` line what
    /// the script refused, the least deflection in the caller's unit; without either, the
    /// reader says what DRAWEXE said last.
    #[test]
    fn drawexe_s_result_line_is_read() {
        let limits = ReadLimits { faces: 7, triangles: 9, ..ReadLimits::DEFAULT };
        let result = |said: &str| result(said, 0.1, limits);
        assert_eq!(result("noise\nRESULT 26 1\n"), Ok((26, true)));
        assert_eq!(result("RESULT 3 0"), Ok((3, false)));
        let said = "Could not read file in.stp , abandon".to_owned();
        assert_eq!(
            result(&format!(" File STEP to read : in.stp\n{said}\n\n")),
            Err(ReadError::NotRead { said })
        );
        assert!(matches!(result("RESULT 3 2"), Err(ReadError::NotRead { .. })));
        assert!(matches!(result("RESULT -1 0"), Err(ReadError::NotRead { .. })));
        assert_eq!(
            result("REFUSED faces\n"),
            Err(ReadError::TooLarge { what: Size::Faces, limit: 7 })
        );
        assert_eq!(
            result("RESULT 3 0\nREFUSED triangles"),
            Err(ReadError::TooLarge { what: Size::Triangles, limit: 9 })
        );
        assert_eq!(result("REFUSED deflection 2.5e-4"), Err(ReadError::TooFine { least: 2.5e-5 }));
        for least in ["0", "-1", "nan", "inf", "x"] {
            let said = format!("REFUSED deflection {least}");
            assert_eq!(result(&said), Err(ReadError::NotRead { said }));
        }
    }
}
